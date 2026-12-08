import { describe, expect, it } from "vitest";
import { createInitialAppState, DRAWER_NAV_ITEMS } from "../src/lib/appState";
import {
  mergeSyncedSnapshotIntoAppState,
  openBotSyncSnapshot,
  sealBotSyncSnapshot,
  snapshotFromAppState,
} from "../src/lib/botSync";
import {
  exchangePluginOAuthHandoff,
  fetchPluginOAuthProviders,
  MOBILE_PLUGIN_OAUTH_REDIRECT_URI,
  oauthProviderCtaLabel,
  parsePluginOAuthCallbackUrl,
  PluginOAuthNotConfiguredError,
  refreshPluginOAuthToken,
  startPluginOAuth,
} from "../src/lib/gatewayApi";
import {
  applyRoutineCadencePreset,
  formatScheduleLabel,
  migrateLegacyRoutines,
  readRoutineSentence,
  routinesForBot,
  routinesForGroup,
  type RoutineSummary,
} from "../src/lib/routines";

describe("per-Bot & per-Group Routines + encrypted botSync parity", () => {
  it("keeps global Drawer nav free of Routines and isolates Bot vs Group routines", () => {
    expect(DRAWER_NAV_ITEMS.map((i) => i.route)).toEqual(["models"]);

    expect(
      applyRoutineCadencePreset(
        "",
        "Every 30 minutes",
        "Every 30 minutes check Gmail and draft replies"
      )
    ).toBe("Every 30 minutes check Gmail and draft replies");
    expect(
      applyRoutineCadencePreset(
        "check GitHub PRs",
        "Weekdays at 8:30",
        "Weekdays at 8:30 review priorities"
      )
    ).toBe("Weekdays at 8:30 check GitHub PRs");

    const reading = readRoutineSentence("Weekdays at 8:30 summarize Launch Squad");
    expect(reading.kind).toBe("ready");
    if (reading.kind === "ready") {
      expect(reading.draft.cron).toBe("30 8 * * 1-5");
      expect(formatScheduleLabel(reading.draft.cron!)).toBe("Weekdays 8:30 (30 8 * * 1-5)");
    }

    const legacyUnscoped: RoutineSummary = {
      id: "rtn-legacy",
      coworkerId: "",
      coworkerName: "",
      title: "Legacy digest",
      instruction: "Daily at 9:00 send digest",
      schedule: "Daily 9:00 (0 9 * * *)",
      cron: "0 9 * * *",
      timezone: "Local",
      enabled: true,
      nextRunAt: "Daily 09:00",
    };
    const botRtn: RoutineSummary = {
      id: "rtn-bot-1",
      coworkerId: "cw-coding",
      coworkerName: "Code Specialist",
      title: "PR triage",
      instruction: "Every 30 minutes review open PRs",
      schedule: "Every 30m (*/30 * * * *)",
      cron: "*/30 * * * *",
      timezone: "Local",
      enabled: true,
      nextRunAt: "Every 30m",
    };
    const grpRtn: RoutineSummary = {
      id: "rtn-grp-1",
      coworkerId: "cw-general",
      coworkerName: "Launch Squad",
      groupId: "grp-launch",
      title: "Squad standup",
      instruction: "Weekdays at 8:30 run standup",
      schedule: "Weekdays 8:30 (30 8 * * 1-5)",
      cron: "30 8 * * 1-5",
      timezone: "Local",
      enabled: true,
      nextRunAt: "Weekdays 08:30",
    };

    const migrated = migrateLegacyRoutines([legacyUnscoped, botRtn, grpRtn]);
    expect(routinesForBot(migrated, "cw-general").map((r) => r.id)).toEqual([
      "rtn-legacy",
    ]);
    expect(routinesForBot(migrated, "cw-coding").map((r) => r.id)).toEqual([
      "rtn-bot-1",
    ]);
    expect(routinesForGroup(migrated, "grp-launch").map((r) => r.id)).toEqual([
      "rtn-grp-1",
    ]);
  });

  it("roundtrips Bot & Group routines through encrypted botSync and enforces deletion tombstones", async () => {
    const devA = createInitialAppState();
    devA.groups = [
      {
        id: "grp-launch",
        name: "Launch Squad",
        memberBotIds: ["cw-general"],
        pinned: true,
        createdAt: "Now",
      },
    ];
    devA.routines = [
      {
        id: "rtn-sync-bot",
        coworkerId: "cw-general",
        coworkerName: "Orchestrator Bot",
        title: "Inbox check",
        instruction: "Every 30 minutes check Gmail and draft replies",
        schedule: "Every 30m (*/30 * * * *)",
        cron: "*/30 * * * *",
        timezone: "Local",
        enabled: true,
        nextRunAt: "Every 30m",
        lastRunAt: "18:30",
        lastRunStatus: "succeeded",
        lastRunEpochSecs: 1796720400,
      },
      {
        id: "rtn-sync-grp",
        coworkerId: "cw-general",
        coworkerName: "Launch Squad",
        groupId: "grp-launch",
        title: "Standup",
        instruction: "Weekdays at 8:30 run standup",
        schedule: "Weekdays 8:30 (30 8 * * 1-5)",
        cron: "30 8 * * 1-5",
        timezone: "Local",
        enabled: true,
        nextRunAt: "Weekdays 08:30",
      },
    ];

    const snap = snapshotFromAppState(devA);
    expect(snap.routines?.length).toBe(2);
    const sealed = await sealBotSyncSnapshot("org-eigna-1", "alex@acme.example", snap);
    const opened = await openBotSyncSnapshot("org-eigna-1", "alex@acme.example", sealed);

    const devB = createInitialAppState();
    const { nextState, report } = mergeSyncedSnapshotIntoAppState(devB, opened);
    expect(report.addedRoutines).toBe(2);
    expect(routinesForBot(nextState.routines, "cw-general")).toHaveLength(1);
    expect(routinesForGroup(nextState.routines, "grp-launch")).toHaveLength(1);

    // Tombstone deletion prevents resurrection on next sync pull.
    const afterDelete = {
      ...nextState,
      routines: nextState.routines.filter((r) => r.id !== "rtn-sync-bot"),
      deletedRoutineIds: ["rtn-sync-bot"],
    };
    const mergedAgain = mergeSyncedSnapshotIntoAppState(afterDelete, opened).nextState;
    expect(routinesForBot(mergedAgain.routines, "cw-general")).toHaveLength(0);
    expect(routinesForGroup(mergedAgain.routines, "grp-launch")).toHaveLength(1);
  });
});

describe("1-click browser OAuth plugins client (recorded mocks)", () => {
  it("parses mobile deep-link handoff and error callbacks cleanly", () => {
    expect(oauthProviderCtaLabel("gmail")).toBe("Continue with Google");
    expect(oauthProviderCtaLabel("github")).toBe("Continue with GitHub");
    expect(oauthProviderCtaLabel("slack")).toBe("Continue with Slack");
    expect(oauthProviderCtaLabel("linear")).toBe("Continue with Linear");
    expect(oauthProviderCtaLabel("stripe")).toBe("Continue with Stripe");

    expect(
      parsePluginOAuthCallbackUrl(
        "eigna-bots://oauth/callback?handoff_code=hc_mobile_123&provider=gmail&account=alex%40acme.example"
      )
    ).toEqual({
      kind: "handoff",
      handoffCode: "hc_mobile_123",
      provider: "gmail",
      account: "alex@acme.example",
    });

    expect(
      parsePluginOAuthCallbackUrl(
        "eigna-bots://oauth/callback?error=access_denied&provider=github"
      )
    ).toEqual({
      kind: "error",
      error: "access_denied",
      provider: "github",
    });

    expect(parsePluginOAuthCallbackUrl("eigna://bot/cw-general")).toBeNull();
  });

  it("handles providers, start 200, start 503 unconfigured, exchange, and refresh via mock fetch", async () => {
    const auth = { sessionCookie: "__Host-eigna=mock-session", apiKey: null };

    const providers = await fetchPluginOAuthProviders(
      "https://api.eigna.ai",
      auth,
      async () =>
        new Response(
          JSON.stringify({
            providers: [
              {
                slug: "gmail",
                name: "Gmail",
                configured: true,
                callback_url: "https://api.eigna.ai/v1/plugins/oauth/gmail/callback",
                scopes: ["gmail.readonly", "gmail.compose"],
              },
              {
                slug: "github",
                name: "GitHub",
                configured: true,
                callback_url: "https://api.eigna.ai/v1/plugins/oauth/github/callback",
                scopes: ["read:user", "repo"],
              },
            ],
          }),
          { status: 200 }
        )
    );
    expect(providers).toHaveLength(2);
    expect(providers[0].configured).toBe(true);

    const started = await startPluginOAuth(
      "https://api.eigna.ai",
      auth,
      "gmail",
      MOBILE_PLUGIN_OAUTH_REDIRECT_URI,
      async (input, init) => {
        expect(String(input)).toBe("https://api.eigna.ai/v1/plugins/oauth/gmail/start");
        expect(JSON.parse(String(init?.body))).toEqual({
          redirect_uri: "eigna-bots://oauth/callback",
        });
        return new Response(
          JSON.stringify({
            authorize_url: "https://accounts.google.com/o/oauth2/v2/auth?state=st_mob",
            state: "st_mob",
            expires_in_secs: 600,
          }),
          { status: 200 }
        );
      }
    );
    expect(started.authorize_url).toContain("accounts.google.com");

    await expect(
      startPluginOAuth(
        "https://api.eigna.ai",
        auth,
        "slack",
        MOBILE_PLUGIN_OAUTH_REDIRECT_URI,
        async () =>
          new Response(
            JSON.stringify({
              error: "oauth_provider_not_configured",
              provider: "slack",
              callback_url: "https://api.eigna.ai/v1/plugins/oauth/slack/callback",
              message: "Slack OAuth is not configured.",
            }),
            { status: 503 }
          )
      )
    ).rejects.toBeInstanceOf(PluginOAuthNotConfiguredError);

    const exchanged = await exchangePluginOAuthHandoff(
      "https://api.eigna.ai",
      auth,
      "hc_mobile_123",
      async () =>
        new Response(
          JSON.stringify({
            provider: "gmail",
            access_token: "ya29.mobile_access",
            refresh_token: "1//mobile_refresh",
            expires_in_secs: 3600,
            scope: "gmail.readonly gmail.compose",
            account_label: "alex@acme.example",
          }),
          { status: 200 }
        )
    );
    expect(exchanged.account_label).toBe("alex@acme.example");
    expect(exchanged.access_token).toBe("ya29.mobile_access");

    const refreshed = await refreshPluginOAuthToken(
      "https://api.eigna.ai",
      auth,
      "gmail",
      "1//mobile_refresh",
      async () =>
        new Response(
          JSON.stringify({
            access_token: "ya29.mobile_rotated",
            refresh_token: null,
            expires_in_secs: 3599,
            scope: "gmail.readonly gmail.compose",
          }),
          { status: 200 }
        )
    );
    expect(refreshed.access_token).toBe("ya29.mobile_rotated");
  });
});
