import { describe, expect, it } from "vitest";
import {
  applySyncedDevices,
  botDevicePlacement,
  createInitialAppState,
  onlineDeviceCount,
  setCoworkerHostDevice,
} from "../src/lib/appState";
import {
  buildDeviceHeartbeatPayload,
  deriveDeviceIrohNodeId,
  deviceTransportBadgeLabel,
  dispatchToRemoteDevice,
  fetchWorkspaceDevices,
  isPrivateLanIp,
  isTailscaleCgnatIp,
  isValidIrohNodeId,
  loadOrCreateStoredMobileDevice,
  normalizeDeviceHostname,
  openRemoteBotPromptEnvelope,
  parseInterfaceIps,
  pollDeviceRelay,
  resolveBotHostDevice,
  resolveDeviceTransport,
  sealRemoteBotPromptEnvelope,
  sendDeviceHeartbeat,
  toGatewayRelayRequest,
  WorkspaceDevice,
} from "../src/lib/devices";
import { MemoryStore } from "../src/lib/storage";

const RECORDED_MACOS_IFCONFIG = `
lo0: flags=8049<UP,LOOPBACK,RUNNING,MULTICAST> mtu 16384
\tinet 127.0.0.1 netmask 0xff000000
en0: flags=8863<UP,BROADCAST,SMART,RUNNING,SIMPLEX,MULTICAST> mtu 1500
\tinet 192.168.1.185 netmask 0xffffff00 broadcast 192.168.1.255
utun9: flags=8051<UP,POINTOPOINT,RUNNING,MULTICAST> mtu 1280
\tinet 100.121.90.31 --> 100.121.90.31 netmask 0xffffffff
`;

const RECORDED_LINUX_IP_ADDR = `
1: lo    inet 127.0.0.1/8 scope host lo
2: eth0    inet 10.24.8.14/24 brd 10.24.8.255 scope global eth0
5: tailscale0    inet 100.125.204.119/32 scope global tailscale0
`;

function makeDevice(
  overrides: Partial<WorkspaceDevice> & { deviceId: string; hostname: string }
): WorkspaceDevice {
  return {
    deviceId: overrides.deviceId,
    hostname: overrides.hostname,
    displayName:
      overrides.displayName ?? normalizeDeviceHostname(overrides.hostname),
    os: overrides.os ?? "macos",
    arch: overrides.arch ?? "aarch64",
    deviceKind: overrides.deviceKind ?? "mac",
    irohNodeId:
      overrides.irohNodeId ??
      deriveDeviceIrohNodeId(overrides.deviceId, `fp-${overrides.deviceId}`),
    tailscaleIp: overrides.tailscaleIp ?? null,
    lanIp: overrides.lanIp ?? null,
    pqPubkeyFingerprint: overrides.pqPubkeyFingerprint ?? `fp-${overrides.deviceId}`,
    hostedBotIds: overrides.hostedBotIds ?? [],
    online: overrides.online ?? true,
    lastSeenAt: overrides.lastSeenAt ?? "Now",
    isCurrentDevice: overrides.isCurrentDevice ?? false,
  };
}

describe("Multi-device presence & P2P mesh (mobile)", () => {
  it("normalizes hostnames cleanly across macOS, Linux, and Tailscale suffixes", () => {
    expect(normalizeDeviceHostname("Omars-MacBook-Air.local")).toBe(
      "Omars MacBook Air"
    );
    expect(normalizeDeviceHostname("Mac-Studio.local")).toBe("Mac Studio");
    expect(normalizeDeviceHostname("dgx_spark.ts.net")).toBe("dgx spark");
    expect(normalizeDeviceHostname("   ")).toBe("This device");
  });

  it("detects Tailscale CGNAT 100.64.0.0/10 vs private LAN IPs from recorded interface fixtures", () => {
    expect(isTailscaleCgnatIp("100.64.0.1")).toBe(true);
    expect(isTailscaleCgnatIp("100.121.90.31")).toBe(true);
    expect(isTailscaleCgnatIp("100.127.255.254")).toBe(true);
    expect(isTailscaleCgnatIp("100.63.255.255")).toBe(false);
    expect(isTailscaleCgnatIp("100.128.0.1")).toBe(false);

    expect(isPrivateLanIp("10.0.0.5")).toBe(true);
    expect(isPrivateLanIp("172.16.0.1")).toBe(true);
    expect(isPrivateLanIp("172.32.0.1")).toBe(false);
    expect(isPrivateLanIp("192.168.1.185")).toBe(true);
    expect(isPrivateLanIp("127.0.0.1")).toBe(false);

    const mac = parseInterfaceIps(RECORDED_MACOS_IFCONFIG);
    expect(mac.tailscaleIp).toBe("100.121.90.31");
    expect(mac.lanIp).toBe("192.168.1.185");

    const linux = parseInterfaceIps(RECORDED_LINUX_IP_ADDR);
    expect(linux.tailscaleIp).toBe("100.125.204.119");
    expect(linux.lanIp).toBe("10.24.8.14");
  });

  it("resolves 5-tier transport priority and exact badge labels", () => {
    const local = makeDevice({
      deviceId: "dev-air",
      hostname: "Omars-MacBook-Air.local",
      tailscaleIp: "100.121.90.31",
      lanIp: "192.168.1.185",
      isCurrentDevice: true,
    });
    expect(isValidIrohNodeId(local.irohNodeId)).toBe(true);

    // 1. Local
    expect(resolveDeviceTransport(local, local)).toBe("local");
    expect(deviceTransportBadgeLabel("local")).toBe("This device");

    // 2. TailscaleDirect
    const tsPeer = makeDevice({
      deviceId: "dev-studio",
      hostname: "Mac-Studio.local",
      tailscaleIp: "100.125.204.119",
      lanIp: "192.168.1.20",
    });
    expect(resolveDeviceTransport(local, tsPeer)).toBe("tailscale_direct");
    expect(deviceTransportBadgeLabel("tailscale_direct")).toBe(
      "Tailscale Direct · PQ"
    );

    // 3. LanDirect
    const lanPeer = makeDevice({
      deviceId: "dev-lan",
      hostname: "Mac-Mini.local",
      tailscaleIp: null,
      lanIp: "192.168.1.50",
    });
    expect(resolveDeviceTransport(local, lanPeer)).toBe("lan_direct");
    expect(deviceTransportBadgeLabel("lan_direct")).toBe("LAN Direct · PQ");

    // 4. IrohP2p
    const irohPeer = makeDevice({
      deviceId: "dev-dgx",
      hostname: "DGX-Spark.local",
      tailscaleIp: null,
      lanIp: "10.0.50.10",
    });
    expect(resolveDeviceTransport(local, irohPeer)).toBe("iroh_p2p");
    expect(deviceTransportBadgeLabel("iroh_p2p")).toBe("P2P Mesh · PQ");

    // 5. PqGatewayRelay
    const relayPeer = makeDevice({
      deviceId: "dev-phone",
      hostname: "iPhone.local",
      tailscaleIp: null,
      lanIp: null,
      irohNodeId: "",
    });
    expect(resolveDeviceTransport(local, relayPeer)).toBe("pq_gateway_relay");
    expect(deviceTransportBadgeLabel("pq_gateway_relay")).toBe(
      "Encrypted Relay · PQ"
    );
  });

  it("resolves per-Bot host device for local, pinned remote, and Cloud VM Bots", () => {
    const local = makeDevice({
      deviceId: "dev-air",
      hostname: "Omars-MacBook-Air.local",
      tailscaleIp: "100.121.90.31",
      isCurrentDevice: true,
    });
    const studio = makeDevice({
      deviceId: "dev-studio",
      hostname: "Mac-Studio.local",
      tailscaleIp: "100.125.204.119",
      online: true,
    });
    const devices = [local, studio];

    // Local Bot defaults to current device when hostDeviceId is unset
    const localPlace = resolveBotHostDevice(
      { runtimeMode: "local_free", cloudVmState: "local_only", hostDeviceId: null },
      local,
      devices
    );
    expect(localPlace.label).toBe("Omars MacBook Air");
    expect(localPlace.online).toBe(true);
    expect(localPlace.transport).toBe("local");

    // Remote pinned Bot resolves to Mac Studio over TailscaleDirect
    const remotePlace = resolveBotHostDevice(
      {
        runtimeMode: "local_free",
        cloudVmState: "local_only",
        hostDeviceId: "dev-studio",
      },
      local,
      devices
    );
    expect(remotePlace.label).toBe("Mac Studio");
    expect(remotePlace.online).toBe(true);
    expect(remotePlace.transport).toBe("tailscale_direct");

    // Eigna Cloud Bot resolves to Eigna Cloud
    const cloudPlace = resolveBotHostDevice(
      {
        runtimeMode: "eigna_cloud",
        cloudVmState: "awake",
        hostDeviceId: "dev-studio",
      },
      local,
      devices
    );
    expect(cloudPlace.label).toBe("Eigna Cloud");
    expect(cloudPlace.isCloudVm).toBe(true);
    expect(cloudPlace.deviceId).toBeNull();
  });

  it("persists stable mobile device identity and updates AppState Bot device assignments", async () => {
    const store = new MemoryStore();
    const first = await loadOrCreateStoredMobileDevice(store, {
      platformOs: "ios",
      hostname: "Omars-iPhone.local",
    });
    const second = await loadOrCreateStoredMobileDevice(store, {
      platformOs: "ios",
      hostname: "Omars-iPhone.local",
    });
    expect(second.deviceId).toBe(first.deviceId);
    expect(second.displayName).toBe("Omars iPhone");

    let state = createInitialAppState();
    const studio = makeDevice({
      deviceId: "dev-studio",
      hostname: "Mac-Studio.local",
      tailscaleIp: "100.125.204.119",
      online: true,
    });
    state = applySyncedDevices(state, [studio], "Synced 2 devices");
    expect(onlineDeviceCount(state)).toBe(2);

    state = setCoworkerHostDevice(state, "cw-general", "dev-studio");
    const placement = botDevicePlacement(state, "cw-general");
    expect(placement.label).toBe("Mac Studio");
    expect(placement.deviceId).toBe("dev-studio");
  });

  it("round-trips heartbeat, device list, and zero-plaintext PQ relay dispatch with fallback", async () => {
    const local = makeDevice({
      deviceId: "dev-air",
      hostname: "Omars-MacBook-Air.local",
      tailscaleIp: "100.121.90.31",
      lanIp: "192.168.1.185",
      isCurrentDevice: true,
    });
    const studio = makeDevice({
      deviceId: "dev-studio",
      hostname: "Mac-Studio.local",
      tailscaleIp: "100.125.204.119",
      lanIp: "192.168.1.20",
    });

    const calls: Array<{ url: string; method: string; body: string }> = [];
    const mockFetch: typeof fetch = async (input, init) => {
      const url = String(input);
      const method = init?.method ?? "GET";
      const body = typeof init?.body === "string" ? init.body : "";
      calls.push({ url, method, body });

      if (url.endsWith("/v1/devices/heartbeat")) {
        return new Response(JSON.stringify({ device_id: "dev-air", hostname: "Omars-MacBook-Air.local", online: true }), {
          status: 200,
        });
      }
      if (url.endsWith("/v1/devices")) {
        return new Response(
          JSON.stringify({
            object: "list",
            data: [
              {
                device_id: "dev-studio",
                hostname: "Mac-Studio.local",
                display_name: "Mac Studio",
                os: "macos",
                arch: "aarch64",
                device_kind: "mac",
                iroh_node_id: studio.irohNodeId,
                tailscale_ip: "100.125.204.119",
                lan_ip: "192.168.1.20",
                pq_pubkey_fingerprint: "fp-studio",
                hosted_bot_ids: ["cw-coding"],
                online: true,
                last_seen_at: "Now",
              },
            ],
          }),
          { status: 200 }
        );
      }
      if (url.includes("/eigna/peer/relay") || url.includes("/v1/iroh/peer/")) {
        return new Response("unreachable", { status: 503 });
      }
      if (url.endsWith("/v1/devices/dev-studio/relay") && method === "POST") {
        return new Response(JSON.stringify({ delivered: false }), { status: 200 });
      }
      if (url.endsWith("/v1/devices/dev-studio/relay") && method === "GET") {
        const posted = JSON.parse(calls.find((c) => c.url.endsWith("/v1/devices/dev-studio/relay") && c.method === "POST")!.body);
        return new Response(
          JSON.stringify({
            object: "list",
            data: [{ ...posted, to_device_id: "dev-studio", created_at: "Now" }],
          }),
          { status: 200 }
        );
      }
      return new Response("not found", { status: 404 });
    };

    const auth = { sessionCookie: "__Host-eigna=mock" };
    await sendDeviceHeartbeat(
      "https://api.eigna.ai",
      auth,
      buildDeviceHeartbeatPayload(local),
      mockFetch
    );
    const devices = await fetchWorkspaceDevices(
      "https://api.eigna.ai",
      auth,
      local,
      mockFetch
    );
    expect(devices).toHaveLength(2);
    expect(devices[0].isCurrentDevice).toBe(true);
    expect(devices[1].displayName).toBe("Mac Studio");

    const secretPrompt = "Audit confidential payroll sheet 8821-ZR";
    const payload = {
      messageId: "msg-99",
      conversationId: "conv-3",
      botId: "cw-coding",
      prompt: secretPrompt,
      senderDeviceId: "dev-air",
      targetDeviceId: "dev-studio",
      createdAt: "2026-12-05T03:55:00Z",
    };

    const sealed = sealRemoteBotPromptEnvelope(
      payload,
      "workspace-pq-secret-key",
      "tailscale_direct"
    );
    const wireStr = JSON.stringify(toGatewayRelayRequest(sealed));
    expect(wireStr).not.toContain(secretPrompt);
    expect(wireStr).not.toContain("8821-ZR");
    expect(openRemoteBotPromptEnvelope(sealed, "workspace-pq-secret-key")).toEqual(
      payload
    );

    const outcome = await dispatchToRemoteDevice({
      localDevice: local,
      targetDevice: studio,
      payload,
      sharedSecretKey: "workspace-pq-secret-key",
      gatewayUrl: "https://api.eigna.ai",
      auth,
      fetchImpl: mockFetch,
    });
    expect(outcome.preferredTransport).toBe("tailscale_direct");
    expect(outcome.deliveredVia).toBe("pq_gateway_relay");
    expect(outcome.fallbackUsed).toBe(true);

    // Every outbound request body contained zero plaintext
    for (const c of calls) {
      expect(c.body).not.toContain(secretPrompt);
      expect(c.body).not.toContain("8821-ZR");
    }

    const polled = await pollDeviceRelay(
      "https://api.eigna.ai",
      auth,
      "dev-studio",
      mockFetch
    );
    expect(polled).toHaveLength(1);
    expect(
      openRemoteBotPromptEnvelope(polled[0], "workspace-pq-secret-key")
    ).toEqual(payload);
  });
});
