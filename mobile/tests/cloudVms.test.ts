import fs from "node:fs";
import path from "node:path";
import { describe, expect, it } from "vitest";
import {
  clearCloudVmFiles,
  CloudVmApiError,
  containFitRect,
  CYBERSECURITY_CLOUD_BLOCKED_MSG,
  deleteCloudVm,
  deleteCloudVmIfExists,
  execCloudVm,
  fetchCloudVmScreen,
  isForbiddenCloudVmModel,
  listCloudVmFiles,
  listCloudVms,
  normalizeVaultSecretKey,
  OPEN_ZED_VM_COMMAND,
  openZedInCloudVm,
  pauseCloudVm,
  provisionCloudVm,
  runCloudVmTerminal,
  sanitizeCloudVmProviderOutput,
  scaleCloudVmPointerContain,
  sendCloudVmInput,
  syncCloudVmVault,
  validateVaultSecretKey,
  validateVaultSecretValue,
  wakeCloudVm,
} from "../src/lib/cloudVms";
import {
  applySingleCloudVmView,
  applySyncedCloudVms,
  applySyncedCloudPlan,
  applySyncedDevices,
  botPlacementDisplayLabel,
  coworkerUsesCybersecurityModel,
  createForgedCoworker,
  createInitialAppState,
  setCoworkerHostDevice,
  setCoworkerRuntimeMode,
} from "../src/lib/appState";

function mockJsonResponse(status: number, body: unknown): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: { "content-type": "application/json" },
  });
}

describe("cloudVms client & fail-closed cybersecurity guard", () => {
  it("executes full /v1/cloud-vms lifecycle against recorded gateway fixtures", async () => {
    const calls: Array<{ url: string; method: string; body?: string }> = [];
    const responses: Response[] = [
      mockJsonResponse(201, {
        vm_id: "vm-01",
        bot_id: "cw-video",
        region: "eu",
        runtime: "isolated_microvm",
        power_state: "awake",
        idle_auto_pause_secs: 300,
        last_activity_at: "2026-12-07T03:15:00Z",
        created_at: "2026-12-07T03:10:00Z",
        updated_at: "2026-12-07T03:15:00Z",
      }),
      mockJsonResponse(200, {
        object: "list",
        data: [
          {
            vm_id: "vm-01",
            bot_id: "cw-video",
            region: "eu",
            runtime: "isolated_microvm",
            power_state: "awake",
            idle_auto_pause_secs: 300,
            last_activity_at: "2026-12-07T03:15:00Z",
            created_at: "2026-12-07T03:10:00Z",
            updated_at: "2026-12-07T03:15:00Z",
          },
        ],
      }),
      mockJsonResponse(200, {
        vm_id: "vm-01",
        bot_id: "cw-video",
        region: "eu",
        runtime: "isolated_microvm",
        power_state: "awake",
        idle_auto_pause_secs: 300,
        last_activity_at: "2026-12-07T03:15:30Z",
        created_at: "2026-12-07T03:10:00Z",
        updated_at: "2026-12-07T03:15:30Z",
      }),
      mockJsonResponse(200, {
        exit_code: 0,
        stdout: "Linux eigna-vm 6.12.41 x86_64 GNU/Linux\n",
        stderr: "",
        duration_ms: 95,
      }),
      mockJsonResponse(200, {
        vm_id: "vm-01",
        bot_id: "cw-video",
        region: "eu",
        runtime: "isolated_microvm",
        power_state: "sleeping",
        idle_auto_pause_secs: 300,
        last_activity_at: "2026-12-07T03:16:00Z",
        created_at: "2026-12-07T03:10:00Z",
        updated_at: "2026-12-07T03:16:00Z",
      }),
      mockJsonResponse(200, {
        deleted: true,
        bot_id: "cw-video",
        vm_id: "vm-01",
      }),
    ];

    const fakeFetch = (async (input: RequestInfo | URL, init?: RequestInit) => {
      calls.push({
        url: String(input),
        method: init?.method ?? "GET",
        body: typeof init?.body === "string" ? init.body : undefined,
      });
      return responses.shift()!;
    }) as typeof fetch;

    const auth = { sessionCookie: "eigna_session=test-cookie" };
    const created = await provisionCloudVm(
      "https://api.eigna.ai",
      auth,
      {
        bot_id: "cw-video",
        bot_name: "Video maker",
        model_kind: "media",
        model_id: "roman-video-v2",
      },
      fakeFetch
    );
    expect(created.power_state).toBe("awake");

    const listed = await listCloudVms("https://api.eigna.ai", auth, fakeFetch);
    expect(listed).toHaveLength(1);
    expect(listed[0].bot_id).toBe("cw-video");

    const woke = await wakeCloudVm("https://api.eigna.ai", auth, "cw-video", fakeFetch);
    expect(woke.power_state).toBe("awake");

    const execRes = await execCloudVm(
      "https://api.eigna.ai",
      auth,
      "cw-video",
      ["sh", "-c", "uname -a"],
      15,
      fakeFetch
    );
    expect(execRes.exit_code).toBe(0);
    expect(execRes.stdout).toContain("Linux eigna-vm");

    const paused = await pauseCloudVm("https://api.eigna.ai", auth, "cw-video", fakeFetch);
    expect(paused.power_state).toBe("sleeping");

    const deleted = await deleteCloudVm("https://api.eigna.ai", auth, "cw-video", fakeFetch);
    expect(deleted.deleted).toBe(true);

    expect(calls.map((c) => `${c.method} ${c.url}`)).toEqual([
      "POST https://api.eigna.ai/v1/cloud-vms",
      "GET https://api.eigna.ai/v1/cloud-vms",
      "POST https://api.eigna.ai/v1/cloud-vms/cw-video/wake",
      "POST https://api.eigna.ai/v1/cloud-vms/cw-video/exec",
      "POST https://api.eigna.ai/v1/cloud-vms/cw-video/pause",
      "DELETE https://api.eigna.ai/v1/cloud-vms/cw-video",
    ]);
  });

  it("maps 402, 403, and 503 recorded errors and blocks cybersecurity locally fail-closed", async () => {
    expect(isForbiddenCloudVmModel("cybersecurity", null)).toBe(true);
    expect(isForbiddenCloudVmModel(null, "eigna-cybersecurity-v1")).toBe(true);
    expect(isForbiddenCloudVmModel("security", "eigna-security-v1")).toBe(false);
    expect(isForbiddenCloudVmModel("media", "roman-video-v2")).toBe(false);

    let fetchCount = 0;
    const neverFetch = (async () => {
      fetchCount += 1;
      return mockJsonResponse(200, {});
    }) as typeof fetch;

    await expect(
      provisionCloudVm(
        "https://api.eigna.ai",
        { sessionCookie: "eigna_session=test" },
        { bot_id: "cw-red", model_kind: "cybersecurity" },
        neverFetch
      )
    ).rejects.toMatchObject({
      status: 403,
      code: "cloud_vm_forbidden_for_model_kind",
    });
    expect(fetchCount).toBe(0);

    const err402Fetch = (async () =>
      mockJsonResponse(402, {
        error: { code: "cloud_plan_required", message: "cloud_plan_required" },
      })) as typeof fetch;
    await expect(
      listCloudVms("https://api.eigna.ai", { apiKey: "eigna_test" }, err402Fetch)
    ).rejects.toBeInstanceOf(CloudVmApiError);

    const err503Fetch = (async () =>
      mockJsonResponse(503, {
        error: { code: "cloud_vm_host_unconfigured", message: "cloud_vm_host_unconfigured" },
      })) as typeof fetch;
    await expect(
      listCloudVms("https://api.eigna.ai", { apiKey: "eigna_test" }, err503Fetch)
    ).rejects.toMatchObject({ status: 503, code: "cloud_vm_host_unconfigured" });
  });

  it("blocks cybersecurity bots from switching to eigna_cloud while admitting security and media bots", () => {
    let state = applySyncedCloudPlan(createInitialAppState(), "unlimited").nextState;
    state = {
      ...state,
      models: [
        {
          id: "mod-cyber",
          name: "Red Team Offensive",
          kind: "cybersecurity",
          status: "ready",
          version: "v1",
          tier: "company",
          business: null,
          variant: null,
          packKind: "cybersecurity",
          readiness: null,
          missing: [],
          servingState: null,
          protocolUri: null,
          autoLearningUnits: 0,
          autoLearningTarget: 100,
        },
        {
          id: "mod-sec",
          name: "Defensive Security",
          kind: "security",
          status: "ready",
          version: "v1",
          tier: "company",
          business: null,
          variant: null,
          packKind: "security",
          readiness: null,
          missing: [],
          servingState: null,
          protocolUri: null,
          autoLearningUnits: 0,
          autoLearningTarget: 100,
        },
      ],
      coworkers: state.coworkers.map((cw) =>
        cw.id === "cw-general"
          ? { ...cw, modelChoice: { kind: "eigna", modelId: "mod-cyber" } }
          : cw
      ),
    };

    expect(coworkerUsesCybersecurityModel(state, "cw-general")).toBe(true);
    const blocked = setCoworkerRuntimeMode(state, "cw-general", "eigna_cloud");
    expect(blocked.allowed).toBe(false);
    expect(blocked.error).toBe(CYBERSECURITY_CLOUD_BLOCKED_MSG);
    expect(
      blocked.nextState.coworkers.find((c) => c.id === "cw-general")?.runtimeMode
    ).toBe("local_free");

    // Defensive security IS allowed!
    const secState = {
      ...state,
      coworkers: state.coworkers.map((cw) =>
        cw.id === "cw-general"
          ? { ...cw, modelChoice: { kind: "eigna" as const, modelId: "mod-sec" } }
          : cw
      ),
    };
    expect(coworkerUsesCybersecurityModel(secState, "cw-general")).toBe(false);
    const allowed = setCoworkerRuntimeMode(secState, "cw-general", "eigna_cloud");
    expect(allowed.allowed).toBe(true);
    expect(
      allowed.nextState.coworkers.find((c) => c.id === "cw-general")?.runtimeMode
    ).toBe("eigna_cloud");
  });

  it("handles /screen, /input, /terminal, and /files with provider sanitization and fail-closed cyber guard", async () => {
    const sampleVm = {
      vm_id: "vm-99",
      bot_id: "cw-video",
      region: "eu",
      runtime: "isolated_microvm",
      power_state: "awake",
      idle_auto_pause_secs: 300,
      last_activity_at: "2026-12-07T15:00:00Z",
      created_at: "2026-12-07T14:55:00Z",
      updated_at: "2026-12-07T15:00:00Z",
    };
    const calls: Array<{ method: string; url: string; body?: string }> = [];
    const responses: Response[] = [
      // GET /screen
      mockJsonResponse(200, {
        image_b64: "AQIDBA==",
        width: 1280,
        height: 800,
        url: "https://eigna.ai",
        title: "Eigna Studio",
        has_browser: true,
        has_terminal: true,
        cwd: "/workspace",
        vm: sampleVm,
      }),
      // POST /input navigate
      mockJsonResponse(200, {
        image_b64: "BQYHCA==",
        width: 1280,
        height: 800,
        url: "https://app.eigna.ai",
        title: "Eigna Control Plane",
        has_browser: true,
        has_terminal: true,
        cwd: "/workspace",
        vm: sampleVm,
      }),
      // POST /input click
      mockJsonResponse(200, {
        image_b64: "CQoLDA==",
        width: 1280,
        height: 800,
        url: "https://app.eigna.ai",
        title: "Eigna Control Plane",
        has_browser: true,
        has_terminal: true,
        cwd: "/workspace",
        vm: sampleVm,
      }),
      // POST /terminal with kernel suffix `-fly` that MUST be scrubbed
      mockJsonResponse(200, {
        stdout: "Linux bot-vm 6.12.41-fly #1 SMP x86_64 GNU/Linux\n",
        stderr: "warning: host api.machines.dev unreachable",
        exit_code: 0,
        cwd: "/workspace",
        duration_ms: 42,
        vm: sampleVm,
      }),
      // GET /files?path=src%2Fapp
      mockJsonResponse(200, {
        path: "/workspace/src/app",
        entries: [
          { name: "main.py", is_dir: false, size: 1024 },
          { name: "assets", is_dir: true, size: 0 },
        ],
        vm: sampleVm,
      }),
    ];

    const fakeFetch = (async (input: RequestInfo | URL, init?: RequestInit) => {
      calls.push({
        method: init?.method ?? "GET",
        url: String(input),
        body: typeof init?.body === "string" ? init.body : undefined,
      });
      return responses.shift()!;
    }) as typeof fetch;

    const auth = { sessionCookie: "eigna_session=test" };

    const screen = await fetchCloudVmScreen(
      "https://api.eigna.ai",
      auth,
      "cw-video",
      fakeFetch
    );
    expect(screen.width).toBe(1280);
    expect(screen.height).toBe(800);
    expect(screen.image_b64).toBe("AQIDBA==");
    expect(screen.has_browser).toBe(true);

    const nav = await sendCloudVmInput(
      "https://api.eigna.ai",
      auth,
      "cw-video",
      { action: "navigate", url: "https://app.eigna.ai" },
      fakeFetch
    );
    expect(nav.url).toBe("https://app.eigna.ai");

    const clicked = await sendCloudVmInput(
      "https://api.eigna.ai",
      auth,
      "cw-video",
      { action: "click", x: 320.4, y: 210.6, button: 1 },
      fakeFetch
    );
    expect(clicked.image_b64).toBe("CQoLDA==");
    expect(JSON.parse(calls[2].body!)).toEqual({
      action: "click",
      x: 320,
      y: 211,
      button: 1,
    });

    const term = await runCloudVmTerminal(
      "https://api.eigna.ai",
      auth,
      "cw-video",
      "uname -a",
      fakeFetch
    );
    expect(term.exit_code).toBe(0);
    expect(term.stdout).toContain("6.12.41-eigna");
    expect(term.stdout.toLowerCase()).not.toContain("-fly");
    expect(term.stderr.toLowerCase()).not.toContain("machines.dev");

    const files = await listCloudVmFiles(
      "https://api.eigna.ai",
      auth,
      "cw-video",
      "src/app",
      fakeFetch
    );
    expect(files.path).toBe("/workspace/src/app");
    expect(files.entries).toHaveLength(2);

    expect(calls.map((c) => `${c.method} ${c.url}`)).toEqual([
      "GET https://api.eigna.ai/v1/cloud-vms/cw-video/screen",
      "POST https://api.eigna.ai/v1/cloud-vms/cw-video/input",
      "POST https://api.eigna.ai/v1/cloud-vms/cw-video/input",
      "POST https://api.eigna.ai/v1/cloud-vms/cw-video/terminal",
      "GET https://api.eigna.ai/v1/cloud-vms/cw-video/files?path=src%2Fapp",
    ]);

    // Direct sanitizer test
    expect(sanitizeCloudVmProviderOutput("kernel-6.12-FLY on app.fly.dev")).toBe(
      "kernel-6.12-eigna on cloud.eigna.internal"
    );

    // Path traversal rejected locally with zero network call
    let blockedCalls = 0;
    const neverFetch = (async () => {
      blockedCalls += 1;
      return mockJsonResponse(200, {});
    }) as typeof fetch;

    await expect(
      listCloudVmFiles("https://api.eigna.ai", auth, "cw-video", "../etc", neverFetch)
    ).rejects.toMatchObject({ status: 400, code: "invalid_request" });

    // Cybersecurity fail-closed on screen, input, terminal, files with ZERO network calls
    await expect(
      fetchCloudVmScreen("https://api.eigna.ai", auth, "cw-cybersecurity-1", neverFetch)
    ).rejects.toMatchObject({ status: 403, code: "cloud_vm_forbidden_for_model_kind" });
    await expect(
      sendCloudVmInput(
        "https://api.eigna.ai",
        auth,
        "cw-bot",
        { action: "click", x: 10, y: 10, model_kind: "cybersecurity" },
        neverFetch
      )
    ).rejects.toMatchObject({ status: 403, code: "cloud_vm_forbidden_for_model_kind" });
    await expect(
      runCloudVmTerminal(
        "https://api.eigna.ai",
        auth,
        "cw-bot",
        { command: "ls", model_id: "eigna-cybersecurity-v1" },
        neverFetch
      )
    ).rejects.toMatchObject({ status: 403, code: "cloud_vm_forbidden_for_model_kind" });
    await expect(
      listCloudVmFiles(
        "https://api.eigna.ai",
        auth,
        "cw-bot",
        "",
        neverFetch,
        { model_kind: "cybersecurity" }
      )
    ).rejects.toMatchObject({ status: 403, code: "cloud_vm_forbidden_for_model_kind" });
    expect(blockedCalls).toBe(0);
  });

  it("syncs live /v1/cloud-vms power states and renders exact placement labels across Mobile", () => {
    let state = applySyncedCloudPlan(createInitialAppState(), "pro_cloud").nextState;
    const forged = createForgedCoworker(state, {
      name: "Cloud Analyst",
      role: "Research",
      instructions: "Analyze reports.",
      outfitId: "b05",
      modelChoice: { kind: "eigna", modelId: "eigna-base" },
    });
    state = setCoworkerRuntimeMode(
      forged.nextState,
      forged.coworker.id,
      "eigna_cloud"
    ).nextState;

    // Default sleeping Eigna Cloud label
    expect(botPlacementDisplayLabel(state, forged.coworker.id)).toMatchObject({
      label: "Eigna Cloud · Asleep",
      online: false,
      isCloudVm: true,
      cloudState: "sleeping",
    });

    // Live /v1/cloud-vms poll wakes it to Eigna Cloud · Awake
    state = applySyncedCloudVms(state, [
      {
        vm_id: "vm-100",
        bot_id: forged.coworker.id,
        region: "eu",
        runtime: "isolated_microvm",
        power_state: "awake",
        idle_auto_pause_secs: 300,
        last_activity_at: "2026-12-07T15:10:00Z",
        created_at: "2026-12-07T15:00:00Z",
        updated_at: "2026-12-07T15:10:00Z",
      },
    ]);
    expect(botPlacementDisplayLabel(state, forged.coworker.id)).toMatchObject({
      label: "Eigna Cloud · Awake",
      online: true,
      isCloudVm: true,
      cloudState: "awake",
    });
    expect(state.cloudQuota.activeCloudVms).toBe(1);

    // Pause updates single VM cleanly back to Asleep
    state = applySingleCloudVmView(state, {
      vm_id: "vm-100",
      bot_id: forged.coworker.id,
      region: "eu",
      runtime: "isolated_microvm",
      power_state: "sleeping",
      idle_auto_pause_secs: 300,
      last_activity_at: "2026-12-07T15:15:00Z",
      created_at: "2026-12-07T15:00:00Z",
      updated_at: "2026-12-07T15:15:00Z",
    });
    expect(botPlacementDisplayLabel(state, forged.coworker.id).label).toBe(
      "Eigna Cloud · Asleep"
    );

    // Local & peer Mac device placement labels
    expect(botPlacementDisplayLabel(state, "cw-general").label).toBe("This device");
    state = applySyncedDevices(state, [
      {
        deviceId: "dev-macbook-air",
        hostname: "Omars-MacBook-Air.local",
        displayName: "Omars MacBook Air",
        os: "macos",
        arch: "arm64",
        deviceKind: "mac",
        irohNodeId: "a".repeat(64),
        tailscaleIp: "100.80.1.5",
        lanIp: null,
        pqPubkeyFingerprint: "fp-mba",
        hostedBotIds: ["cw-general"],
        online: true,
        lastSeenAt: "Now",
        isCurrentDevice: false,
      },
    ]);
    state = setCoworkerHostDevice(state, "cw-general", "dev-macbook-air");
    expect(botPlacementDisplayLabel(state, "cw-general")).toMatchObject({
      label: "Omars MacBook Air",
      online: true,
      isCloudVm: false,
      isCurrentDevice: false,
    });
  });

  it("deleteCloudVmIfExists calls DELETE /v1/cloud-vms/:botId and treats 404 as clean success", async () => {
    const calls: Array<{ method: string; url: string }> = [];
    const responses: Response[] = [
      mockJsonResponse(200, { deleted: true, bot_id: "cw-video", vm_id: "vm-1" }),
      mockJsonResponse(404, { error: { code: "not_found", message: "VM not found" } }),
    ];
    const mockFetch = (async (input: RequestInfo | URL, init?: RequestInit) => {
      calls.push({ method: init?.method ?? "GET", url: String(input) });
      return responses.shift()!;
    }) as typeof fetch;

    const auth = { sessionCookie: "__Host-eigna=live-cookie" };
    const destroyed = await deleteCloudVmIfExists(
      "https://api.eigna.ai",
      auth,
      "cw-video",
      mockFetch
    );
    expect(destroyed).toEqual({ deleted: true, bot_id: "cw-video", vm_id: "vm-1" });

    const missing = await deleteCloudVmIfExists(
      "https://api.eigna.ai",
      auth,
      "cw-local",
      mockFetch
    );
    expect(missing).toBeNull();
    expect(calls).toEqual([
      { method: "DELETE", url: "https://api.eigna.ai/v1/cloud-vms/cw-video" },
      { method: "DELETE", url: "https://api.eigna.ai/v1/cloud-vms/cw-local" },
    ]);
  });

  it("clears VM files, syncs Vault secrets, validates keys, and launches Zed via recorded mocks", async () => {
    expect(normalizeVaultSecretKey(" stripe-api key ")).toBe("STRIPE_API_KEY");
    expect(validateVaultSecretKey("github_token")).toEqual({
      ok: true,
      key: "GITHUB_TOKEN",
    });
    expect(validateVaultSecretKey("123_INVALID").ok).toBe(false);
    expect(validateVaultSecretValue("").ok).toBe(false);
    expect(validateVaultSecretValue("line1\nline2").ok).toBe(false);
    expect(validateVaultSecretValue("sk_live_demo_value")).toEqual({
      ok: true,
      value: "sk_live_demo_value",
    });

    const calls: Array<{ method: string; url: string; body?: string }> = [];
    const responses: Response[] = [
      mockJsonResponse(200, { cleared: true, bot_id: "cw-coder", deleted_count: 14 }),
      mockJsonResponse(200, { synced: true, count: 2 }),
      mockJsonResponse(200, {
        exit_code: 0,
        stdout: "Zed launched on :99",
        stderr: "",
        duration_ms: 420,
        vm: {
          vm_id: "vm-09",
          bot_id: "cw-coder",
          region: "eu",
          runtime: "isolated_microvm",
          power_state: "awake",
          idle_auto_pause_secs: 300,
          last_activity_at: "2026-12-08T18:00:00Z",
          created_at: "2026-12-08T17:00:00Z",
          updated_at: "2026-12-08T18:00:00Z",
        },
      }),
    ];
    const mockFetch = (async (input: RequestInfo | URL, init?: RequestInit) => {
      calls.push({
        method: init?.method ?? "GET",
        url: String(input),
        body: typeof init?.body === "string" ? init.body : undefined,
      });
      return responses.shift()!;
    }) as typeof fetch;

    const auth = { sessionCookie: "__Host-eigna=live-cookie" };

    const cleared = await clearCloudVmFiles(
      "https://api.eigna.ai",
      auth,
      "cw-coder",
      mockFetch
    );
    expect(cleared).toEqual({
      cleared: true,
      bot_id: "cw-coder",
      deleted_count: 14,
    });

    const synced = await syncCloudVmVault(
      "https://api.eigna.ai",
      auth,
      "cw-coder",
      {
        "stripe-api-key": "sk_test_123",
        github_token: "ghp_demo_456",
      },
      mockFetch
    );
    expect(synced).toEqual({ synced: true, count: 2 });

    const zed = await openZedInCloudVm(
      "https://api.eigna.ai",
      auth,
      "cw-coder",
      mockFetch
    );
    expect(zed.exit_code).toBe(0);
    expect(zed.stdout).toContain("Zed launched");

    expect(calls[0]).toEqual({
      method: "DELETE",
      url: "https://api.eigna.ai/v1/cloud-vms/cw-coder/files",
      body: undefined,
    });
    expect(calls[1].method).toBe("PUT");
    expect(calls[1].url).toBe("https://api.eigna.ai/v1/cloud-vms/cw-coder/vault");
    expect(JSON.parse(calls[1].body!)).toEqual({
      secrets: {
        STRIPE_API_KEY: "sk_test_123",
        GITHUB_TOKEN: "ghp_demo_456",
      },
    });
    expect(calls[2].method).toBe("POST");
    expect(calls[2].url).toBe("https://api.eigna.ai/v1/cloud-vms/cw-coder/terminal");
    expect(JSON.parse(calls[2].body!).command).toBe(OPEN_ZED_VM_COMMAND);

    // Fail-closed cybersecurity guard applies to clear files, vault sync, and Open Zed too.
    let blockedCalls = 0;
    const neverFetch = (async () => {
      blockedCalls += 1;
      return mockJsonResponse(200, {});
    }) as typeof fetch;
    await expect(
      clearCloudVmFiles("https://api.eigna.ai", auth, "cw-coder", neverFetch, {
        model_kind: "cybersecurity",
      })
    ).rejects.toMatchObject({ status: 403, code: "cloud_vm_forbidden_for_model_kind" });
    await expect(
      syncCloudVmVault(
        "https://api.eigna.ai",
        auth,
        "cw-coder",
        { API_KEY: "val" },
        neverFetch,
        { model_id: "eigna-cybersecurity-v1" }
      )
    ).rejects.toMatchObject({ status: 403, code: "cloud_vm_forbidden_for_model_kind" });
    await expect(
      openZedInCloudVm("https://api.eigna.ai", auth, "cw-coder", neverFetch, {
        model_kind: "cybersecurity",
      })
    ).rejects.toMatchObject({ status: 403, code: "cloud_vm_forbidden_for_model_kind" });
    expect(blockedCalls).toBe(0);
  });

  it("maps aspect-fitted VM screen touches accurately across normal and fullscreen viewports", () => {
    // Exact aspect match (16:9 inside 640x360)
    expect(scaleCloudVmPointerContain(320, 180, 640, 360, 1280, 720)).toEqual({
      x: 640,
      y: 360,
    });

    // Wide pillarboxed container (1200x600 hosting 1280x800 -> image drawn at x=[120..1080])
    expect(containFitRect(1200, 600, 1280, 800)).toEqual({
      offsetX: 120,
      offsetY: 0,
      drawWidth: 960,
      drawHeight: 600,
    });
    expect(scaleCloudVmPointerContain(600, 300, 1200, 600, 1280, 800)).toEqual({
      x: 640,
      y: 400,
    });
    expect(scaleCloudVmPointerContain(120, 0, 1200, 600, 1280, 800)).toEqual({
      x: 0,
      y: 0,
    });
    expect(scaleCloudVmPointerContain(1080, 600, 1200, 600, 1280, 800)).toEqual({
      x: 1279,
      y: 799,
    });
    expect(scaleCloudVmPointerContain(40, 300, 1200, 600, 1280, 800)).toBeNull();
    expect(scaleCloudVmPointerContain(1150, 300, 1200, 600, 1280, 800)).toBeNull();

    // Tall letterboxed phone fullscreen viewport (390x620 hosting 1280x800 -> draw 390x243.75 at y=188.125)
    const phoneRect = containFitRect(390, 620, 1280, 800);
    expect(phoneRect).not.toBeNull();
    expect(phoneRect!.offsetX).toBeCloseTo(0, 5);
    expect(phoneRect!.drawWidth).toBeCloseTo(390, 5);
    expect(phoneRect!.drawHeight).toBeCloseTo(243.75, 5);
    expect(scaleCloudVmPointerContain(195, 310, 390, 620, 1280, 800)).toEqual({
      x: 640,
      y: 400,
    });
    // Dead top/bottom letterbox bars return null
    expect(scaleCloudVmPointerContain(195, 20, 390, 620, 1280, 800)).toBeNull();
    expect(scaleCloudVmPointerContain(195, 600, 390, 620, 1280, 800)).toBeNull();
    expect(scaleCloudVmPointerContain(10, 10, 0, 620, 1280, 800)).toBeNull();

    // CloudVmSheet exposes the fullscreen toggle button and uses letterbox-aware scaling
    const sheetSrc = fs.readFileSync(
      path.resolve(__dirname, "../src/components/CloudVmSheet.tsx"),
      "utf8"
    );
    expect(sheetSrc).toContain("cloud-vm-screen-fullscreen-btn");
    expect(sheetSrc).toContain("⤢ Fullscreen");
    expect(sheetSrc).toContain("⤡ Exit");
    expect(sheetSrc).toContain("scaleCloudVmPointerContain");
  });
});
