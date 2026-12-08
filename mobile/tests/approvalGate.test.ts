import { describe, expect, it } from "vitest";
import {
  applyHandoffOutcomeToGate,
  clearApprovedEntitlement,
  restoreApprovedEntitlement,
} from "../src/lib/approvalGate";
import {
  EIGNA_SESSION_EXPIRED_MSG,
  isEignaSessionExpiredError,
  type EignaAccount,
} from "../src/lib/gatewayApi";
import { MemoryStore } from "../src/lib/storage";

const APPROVED_ACCOUNT: EignaAccount = {
  userId: "usr-hq-1",
  email: "founder@eigna.ai",
  name: "Alex",
  role: "admin",
  orgId: "org-eigna",
  orgSlug: "eigna-labs",
  orgName: "Eigna Labs",
  companyId: "comp-1",
  approved: true,
  memberships: [
    {
      orgId: "org-eigna",
      orgSlug: "eigna-labs",
      orgDisplayName: "Eigna Labs",
      orgSector: "software",
      role: "admin",
    },
  ],
};

describe("Strict HQ Whitelist / Approval Gate (P0)", () => {
  it("starts locked with zero unapproved offline bypass", async () => {
    const store = new MemoryStore();
    const restored = await restoreApprovedEntitlement(store);
    expect(restored).toEqual({ state: "locked", reason: null });
  });

  it("blocks unapproved accounts on 403 company_not_approved and denied", async () => {
    const store = new MemoryStore();

    const denied1 = await applyHandoffOutcomeToGate(store, {
      kind: "refused",
      code: "company_not_approved",
      message: "Your account is not approved in HQ yet.",
    });
    expect(denied1.state).toBe("denied");
    expect((await restoreApprovedEntitlement(store)).state).toBe("locked");

    const denied2 = await applyHandoffOutcomeToGate(store, {
      kind: "complete",
      account: { ...APPROVED_ACCOUNT, approved: false },
      sessionCookie: "__Host-eigna=tok",
    });
    expect(denied2.state).toBe("denied");
    expect((await restoreApprovedEntitlement(store)).state).toBe("locked");
  });

  it("caches verified HQ-approved entitlement offline and rejects tampered receipts", async () => {
    const store = new MemoryStore();
    const res = await applyHandoffOutcomeToGate(
      store,
      {
        kind: "complete",
        account: APPROVED_ACCOUNT,
        sessionCookie: "__Host-eigna=valid_cookie",
      },
      1_700_000_000_000
    );
    expect(res.state).toBe("approved");

    // Offline restore succeeds cleanly with verified device-bound MAC
    const offline = await restoreApprovedEntitlement(store);
    expect(offline.state).toBe("approved");
    if (offline.state === "approved") {
      expect(offline.offlineCached).toBe(true);
      expect(offline.account.email).toBe("founder@eigna.ai");
      expect(offline.sessionCookie).toBe("__Host-eigna=valid_cookie");
    }

    // Tampering with stored entitlement fails closed immediately
    const raw = await store.getItem("eigna_workspace_entitlement_v1");
    expect(raw).toBeTruthy();
    const tampered = JSON.parse(raw!);
    tampered.email = "attacker@evil.example";
    tampered.account.email = "attacker@evil.example";
    await store.setItem("eigna_workspace_entitlement_v1", JSON.stringify(tampered));

    const afterTamper = await restoreApprovedEntitlement(store);
    expect(afterTamper.state).toBe("locked");
  });

  it("clears entitlement on sign-out and re-locks immediately", async () => {
    const store = new MemoryStore();
    await applyHandoffOutcomeToGate(store, {
      kind: "complete",
      account: APPROVED_ACCOUNT,
      sessionCookie: "__Host-eigna=valid_cookie",
    });
    expect((await restoreApprovedEntitlement(store)).state).toBe("approved");

    await clearApprovedEntitlement(store);
    expect((await restoreApprovedEntitlement(store)).state).toBe("locked");
    expect(await store.getItem("eigna_session_cookie")).toBeNull();
  });

  it("locks on Sign-In when receipt exists without a live session_cookie or handoff omits cookie", async () => {
    const store = new MemoryStore();

    // Handoff without a session cookie MUST fail closed (never unlock).
    const noCookieHandoff = await applyHandoffOutcomeToGate(store, {
      kind: "complete",
      account: APPROVED_ACCOUNT,
      sessionCookie: null,
    });
    expect(noCookieHandoff.state).toBe("locked");
    expect((await restoreApprovedEntitlement(store)).state).toBe("locked");

    // Valid sign-in seals both receipt and session cookie.
    const ok = await applyHandoffOutcomeToGate(store, {
      kind: "complete",
      account: APPROVED_ACCOUNT,
      sessionCookie: "__Host-eigna=valid_cookie",
    });
    expect(ok.state).toBe("approved");

    // Deleting only the session cookie while leaving the valid receipt MUST lock with expired notice.
    await store.deleteItem("eigna_session_cookie");
    const missingCookie = await restoreApprovedEntitlement(store);
    expect(missingCookie).toEqual({
      state: "locked",
      reason: EIGNA_SESSION_EXPIRED_MSG,
    });

    // 401/unauthorized triggers session expiration; offline network errors do NOT.
    expect(isEignaSessionExpiredError(new Error("Eigna session returned HTTP 401."))).toBe(true);
    expect(isEignaSessionExpiredError({ status: 401, code: "unauthorized" })).toBe(true);
    expect(isEignaSessionExpiredError(new Error("Network request failed"))).toBe(false);
    expect(isEignaSessionExpiredError(new Error("Eigna session returned HTTP 503."))).toBe(false);
  });
});
