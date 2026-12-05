# `eigna-sandboxd` Production Linux KVM + Firecracker + OpenZFS Deploy Kit

Turnkey deployment manifests for running Eigna Cloud Bots (one isolated Firecracker microVM and one post-quantum AES-256-GCM OpenZFS Copy-on-Write volume per Bot) on Ubuntu 24.04 LTS bare-metal KVM hosts or Google Cloud Compute Engine nested-virtualization instances.

## Contents

- [`cloud-init-kvm-zfs.yaml`](cloud-init-kvm-zfs.yaml): Ubuntu 24.04 LTS cloud-init manifest installing KVM, `vhost_vsock`, SHA-256 verified Firecracker `v1.18.0` (`/usr/bin/firecracker`, `/usr/bin/jailer`), OpenZFS `eigna-pool` with AES-256-GCM encrypted `eigna-pool/base@golden`, volatile tmpfs `/run/eigna-sandboxd/keys`, `ufw` deny-all-inbound firewall, `eigna-sandboxd.service`, and the 5-minute idle auto-pause sweep timer.
- [`eigna-sandboxd.service`](eigna-sandboxd.service): Standalone hardened systemd unit matching `eigna-sandboxd --config /etc/eigna-sandboxd/config.json`.
- [`smoke-verify.sh`](smoke-verify.sh): Non-destructive host verifier checking `/dev/kvm`, Firecracker, ZFS pool encryption and golden snapshot, `--check` and `/health`, `<150 ms` microVM bringup target, 5-minute auto-pause timer, and zero exposed inbound TCP ports.

## 1-Command Launch

### Option A: Swiss / EU Bare-Metal KVM Host (Ubuntu 24.04 LTS)

Pass [`cloud-init-kvm-zfs.yaml`](cloud-init-kvm-zfs.yaml) as `user-data` when provisioning the server (attach a dedicated NVMe disk at `/dev/nvme1n1` for `eigna-pool`; single-disk hosts automatically fall back to a 64 GiB sparse ZFS backing image).

### Option B: Cloud Compute Engine (Nested KVM)

```bash
gcloud compute instances create eigna-sandboxd-ch-01 \
  --zone=europe-west6-a \
  --machine-type=c3-standard-8 \
  --enable-nested-virtualization \
  --image-family=ubuntu-2404-lts-amd64 \
  --image-project=ubuntu-os-cloud \
  --boot-disk-size=100GB \
  --boot-disk-type=hyperdisk-balanced \
  --no-address \
  --metadata-from-file=user-data=sandboxd/deploy/cloud-init-kvm-zfs.yaml
```

> Use Cloud NAT for outbound internet access so the host carries zero public IP address and zero open inbound ports. All client-to-Bot ACP sessions travel strictly outbound over `iroh` QUIC P2P and `https://relay.eigna.ai` sealed inside `eigna://` post-quantum envelopes.

## Install Binary, Stage Guest Images, and Verify

```bash
# 1. Build Linux release binary and install to /usr/local/bin/eigna-sandboxd
cargo build --release -p eigna-sandboxd
sudo install -m 0755 target/release/eigna-sandboxd /usr/local/bin/eigna-sandboxd

# 2. Stage golden Linux 6.1 kernel and read-only rootfs matching /etc/eigna-sandboxd/config.json
sudo install -m 0644 vmlinux-6.1 /var/lib/eigna-sandboxd/images/vmlinux-6.1
sudo install -m 0644 rootfs-golden.ext4 /var/lib/eigna-sandboxd/images/rootfs-golden.ext4

# 3. Validate config offline, start daemon + 5-minute auto-pause timer, and run smoke checks
sudo /usr/local/bin/eigna-sandboxd --config /etc/eigna-sandboxd/config.json --check
sudo systemctl enable --now eigna-sandboxd.service eigna-sandboxd-sweep.timer
sudo bash sandboxd/deploy/smoke-verify.sh
```

## Security and Tenancy Guarantees

- **Zero Open Inbound Ports**: `eigna-sandboxd` binds its local control server strictly to `127.0.0.1:7443`, `ufw` drops all inbound traffic, and microVMs communicate outbound via `iroh` / `eigna://` PQ envelopes.
- **Hardware Isolation**: Dedicated kernel, read-only rootfs, `smt: false`, strict Firecracker `seccomp_level: 2`, dedicated UID/GID `10000:10000` jailer chroot, unique virtio-vsock CID, and disjoint ZFS CoW dataset `eigna-pool/orgs/<org>/bots/<bot>`.
- **Scale-to-Zero Auto-Pause**: `eigna-sandboxd-sweep.timer` invokes `POST http://127.0.0.1:7443/v1/bots/sweep-idle` every 60 seconds, enforcing the default 300-second (5-minute) idle auto-pause and hard `$0` credit cutoff.
