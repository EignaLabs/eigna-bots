import { describe, expect, it } from "vitest";
import {
  CloudVmApiError,
  CYBERSECURITY_CLOUD_BLOCKED_MSG,
  deleteCloudVm,
  execCloudVm,
  isForbiddenCloudVmModel,
  listCloudVms,
  pauseCloudVm,
  provisionCloudVm,
  wakeCloudVm,
} from "../src/lib/cloudVms";
import {
  applySyncedCloudPlan,
  coworkerUsesCybersecurityModel,
  createInitialAppState,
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
});
