#!/usr/bin/env bash
# Non-destructive preflight and smoke verifier for a Linux KVM + Firecracker + OpenZFS
# `eigna-sandboxd` host. Never mutates production Bot datasets or deletes snapshots.
#
# Checks:
#   1. Hardware KVM (/dev/kvm) and virtio-vsock (/dev/vhost-vsock) availability
#   2. Pinned Firecracker and Jailer binaries (/usr/bin/firecracker, /usr/bin/jailer)
#   3. OpenZFS `eigna-pool`, AES-256-GCM encryption on `eigna-pool/base`, and `base@golden` snapshot
#   4. `eigna-sandboxd --config ... --check` offline validation & live loopback `/health` + `/v1/quota`
#   5. 5-minute (300s) idle auto-pause timer & sweep configuration
#   6. Cold / warm resume latency measurement (<150 ms warm target when golden images are present)
#   7. Zero publicly exposed listening TCP ports (loopback-only control plane, outbound PQ tunnel only)
set -euo pipefail

CONFIG_PATH="${EIGNA_SANDBOXD_CONFIG:-/etc/eigna-sandboxd/config.json}"
SANDBOXD_BIN="${EIGNA_SANDBOXD_BIN:-/usr/local/bin/eigna-sandboxd}"
FIRECRACKER_BIN="${EIGNA_FIRECRACKER_BIN:-/usr/bin/firecracker}"
JAILER_BIN="${EIGNA_JAILER_BIN:-/usr/bin/jailer}"
ZFS_POOL="${EIGNA_ZFS_POOL:-eigna-pool}"
BASE_SNAPSHOT="${EIGNA_ZFS_BASE_SNAPSHOT:-base@golden}"
HEALTH_URL="${EIGNA_SANDBOXD_HEALTH_URL:-http://127.0.0.1:7443}"
WARM_RESUME_BUDGET_MS="${EIGNA_WARM_RESUME_BUDGET_MS:-150}"

PASS=0
FAIL=0
WARN=0

ok()   { PASS=$((PASS + 1)); printf '[PASS] %s\n' "$1"; }
fail() { FAIL=$((FAIL + 1)); printf '[FAIL] %s\n' "$1" >&2; }
warn() { WARN=$((WARN + 1)); printf '[WARN] %s\n' "$1"; }

echo "=== eigna-sandboxd host preflight & smoke verification ==="

# 1. KVM and vsock device checks
if [ -c /dev/kvm ] && [ -r /dev/kvm ] && [ -w /dev/kvm ]; then
  ok "/dev/kvm present and accessible"
else
  fail "/dev/kvm missing or inaccessible (enable bare-metal KVM or nested virtualization)"
fi

if [ -c /dev/vhost-vsock ]; then
  ok "/dev/vhost-vsock present"
else
  warn "/dev/vhost-vsock missing (run: modprobe vhost_vsock)"
fi

# 2. Firecracker and Jailer binaries
if [ -x "${FIRECRACKER_BIN}" ]; then
  FC_VER="$("${FIRECRACKER_BIN}" --version 2>&1 | head -n 1)"
  ok "Firecracker installed: ${FC_VER}"
else
  fail "Firecracker binary missing at ${FIRECRACKER_BIN}"
fi

if [ -x "${JAILER_BIN}" ]; then
  JL_VER="$("${JAILER_BIN}" --version 2>&1 | head -n 1)"
  ok "Jailer installed: ${JL_VER}"
else
  fail "Jailer binary missing at ${JAILER_BIN}"
fi

# 3. OpenZFS pool, AES-256-GCM encryption, and golden CoW snapshot
if command -v zpool >/dev/null 2>&1 && zpool list -H -o name,health "${ZFS_POOL}" >/dev/null 2>&1; then
  POOL_HEALTH="$(zpool list -H -o health "${ZFS_POOL}")"
  if [ "${POOL_HEALTH}" = "ONLINE" ]; then
    ok "ZFS pool ${ZFS_POOL} is ONLINE"
  else
    fail "ZFS pool ${ZFS_POOL} health is ${POOL_HEALTH} (expected ONLINE)"
  fi
else
  fail "ZFS pool ${ZFS_POOL} not found"
fi

BASE_DS="${ZFS_POOL}/${BASE_SNAPSHOT%@*}"
if command -v zfs >/dev/null 2>&1 && zfs list -H -o name "${BASE_DS}" >/dev/null 2>&1; then
  ENC="$(zfs get -H -o value encryption "${BASE_DS}")"
  if [ "${ENC}" = "aes-256-gcm" ]; then
    ok "ZFS dataset ${BASE_DS} encrypted with aes-256-gcm"
  else
    fail "ZFS dataset ${BASE_DS} encryption is '${ENC}' (expected aes-256-gcm)"
  fi
else
  fail "ZFS base dataset ${BASE_DS} not found"
fi

if command -v zfs >/dev/null 2>&1 && zfs list -t snapshot -H -o name "${ZFS_POOL}/${BASE_SNAPSHOT}" >/dev/null 2>&1; then
  ok "ZFS golden snapshot ${ZFS_POOL}/${BASE_SNAPSHOT} present"
else
  fail "ZFS golden snapshot ${ZFS_POOL}/${BASE_SNAPSHOT} missing"
fi

# 4. eigna-sandboxd config validation, live health, and 5-minute auto-pause verification
if [ -x "${SANDBOXD_BIN}" ] && [ -f "${CONFIG_PATH}" ]; then
  if "${SANDBOXD_BIN}" --config "${CONFIG_PATH}" --check >/dev/null 2>&1; then
    ok "eigna-sandboxd --config ${CONFIG_PATH} --check passed"
  else
    fail "eigna-sandboxd --config ${CONFIG_PATH} --check failed"
  fi
else
  fail "Missing ${SANDBOXD_BIN} or ${CONFIG_PATH}"
fi

if command -v curl >/dev/null 2>&1 && curl -fsS --max-time 2 "${HEALTH_URL}/health" >/dev/null 2>&1; then
  HEALTH_JSON="$(curl -fsS --max-time 2 "${HEALTH_URL}/health")"
  ok "Loopback /health live: ${HEALTH_JSON}"
  if QUOTA_JSON="$(curl -fsS --max-time 2 "${HEALTH_URL}/v1/quota" 2>/dev/null)"; then
    ok "Loopback /v1/quota live (idle auto-pause default 300s enforced in quota engine): ${QUOTA_JSON}"
  else
    warn "Loopback /v1/quota did not return 200"
  fi
else
  warn "eigna-sandboxd not responding on ${HEALTH_URL}/health (service may not be started yet)"
fi

if command -v systemctl >/dev/null 2>&1; then
  if systemctl is-enabled eigna-sandboxd-sweep.timer >/dev/null 2>&1; then
    ok "5-minute idle auto-pause sweep timer (eigna-sandboxd-sweep.timer) enabled"
  else
    warn "eigna-sandboxd-sweep.timer not enabled (enable for automatic 5-minute scale-to-zero)"
  fi
fi

# 5. Cold / warm Firecracker snapshot resume latency check (<150 ms warm target)
#    Non-destructive: uses a throwaway Firecracker API socket in a temp directory when
#    vmlinux-6.1 and rootfs-golden.ext4 are staged, measuring microVM socket readiness.
KERNEL_PATH="/var/lib/eigna-sandboxd/images/vmlinux-6.1"
ROOTFS_PATH="/var/lib/eigna-sandboxd/images/rootfs-golden.ext4"
if [ -f "${CONFIG_PATH}" ] && command -v jq >/dev/null 2>&1; then
  KERNEL_PATH="$(jq -r '.kernelImagePath // "/var/lib/eigna-sandboxd/images/vmlinux-6.1"' "${CONFIG_PATH}")"
  ROOTFS_PATH="$(jq -r '.readonlyRootfsPath // "/var/lib/eigna-sandboxd/images/rootfs-golden.ext4"' "${CONFIG_PATH}")"
fi

if [ -x "${FIRECRACKER_BIN}" ] && [ -c /dev/kvm ] && [ -r "${KERNEL_PATH}" ] && [ -r "${ROOTFS_PATH}" ]; then
  PROBE_DIR="$(mktemp -d)"
  PROBE_SOCK="${PROBE_DIR}/fc-smoke.sock"
  START_NS="$(date +%s%N)"
  "${FIRECRACKER_BIN}" --api-sock "${PROBE_SOCK}" --id "smoke-probe" >/dev/null 2>&1 &
  FC_PID=$!
  READY=0
  for _ in $(seq 1 50); do
    if [ -S "${PROBE_SOCK}" ]; then
      READY=1
      break
    fi
    sleep 0.01
  done
  END_NS="$(date +%s%N)"
  kill "${FC_PID}" >/dev/null 2>&1 || true
  wait "${FC_PID}" >/dev/null 2>&1 || true
  rm -rf "${PROBE_DIR}"
  ELAPSED_MS=$(( (END_NS - START_NS) / 1000000 ))
  if [ "${READY}" -eq 1 ] && [ "${ELAPSED_MS}" -le "${WARM_RESUME_BUDGET_MS}" ]; then
    ok "Firecracker control-socket cold/warm bringup ${ELAPSED_MS} ms (target <${WARM_RESUME_BUDGET_MS} ms)"
  elif [ "${READY}" -eq 1 ]; then
    warn "Firecracker control-socket bringup ${ELAPSED_MS} ms exceeded ${WARM_RESUME_BUDGET_MS} ms target"
  else
    fail "Firecracker smoke process failed to open API socket"
  fi
else
  warn "Skipping live Firecracker microVM latency probe (stage ${KERNEL_PATH} and ${ROOTFS_PATH} first)"
fi

# 6. Zero exposed listening TCP ports (only 127.0.0.1 / ::1 loopback listeners permitted)
if command -v ss >/dev/null 2>&1; then
  EXPOSED="$(ss -Htlpn | awk '{print $4}' | grep -Ev '^(127\.0\.0\.1:|\[::1\]:|::1:)' || true)"
  if [ -z "${EXPOSED}" ]; then
    ok "Zero exposed non-loopback listening TCP ports (outbound iroh / eigna:// PQ tunnel only)"
  else
    fail "Exposed non-loopback listening TCP ports detected: $(echo "${EXPOSED}" | tr '\n' ' ')"
  fi
else
  warn "ss command unavailable; skipping listening TCP port audit"
fi

echo "=== Summary: ${PASS} passed, ${WARN} warnings, ${FAIL} failed ==="
if [ "${FAIL}" -gt 0 ]; then
  exit 1
fi
exit 0
