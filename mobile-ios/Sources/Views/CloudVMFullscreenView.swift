import SwiftUI
import UIKit

/// Dedicated interactive fullscreen Cloud microVM workspace with letterbox-aware pointer scaling.
public struct CloudVMFullscreenView: View {
    @Bindable var store: AppStore
    public let botId: String
    @Environment(\.eignaPalette) private var palette
    @Environment(\.dismiss) private var dismiss

    @State private var inputDraft = ""
    @State private var lastTapBadge: String?
    @State private var tapRingPoint: CGPoint?
    @State private var tapRingTask: Task<Void, Never>?

    public init(store: AppStore, botId: String) {
        self.store = store
        self.botId = botId
    }

    private var botName: String {
        store.bots.first(where: { $0.id == botId })?.name ?? "Cloud Bot"
    }

    private var snapshot: CloudVMScreenSnapshot? {
        store.vmScreens[botId]
    }

    private var vm: CloudVMView? {
        store.cloudVMs[botId] ?? snapshot?.vm
    }

    private var takingOver: Bool {
        store.vmTakeoverActive[botId] ?? false
    }

    public var body: some View {
        ZStack {
            Color(red: 0.043, green: 0.047, blue: 0.055).ignoresSafeArea()

            VStack(spacing: 0) {
                // Top HUD toolbar
                HStack(spacing: 8) {
                    VStack(alignment: .leading, spacing: 2) {
                        HStack(spacing: 6) {
                            Circle()
                                .fill(vm?.isAwake == true ? palette.okInk.swiftUIColor : palette.warnInk.swiftUIColor)
                                .frame(width: 8, height: 8)
                            Text(botName)
                                .font(.subheadline.weight(.semibold))
                                .foregroundStyle(.white)
                                .lineLimit(1)
                            StatusPill("VM", bg: Color.white.opacity(0.12), fg: Color.white.opacity(0.9))
                                .fixedSize(horizontal: true, vertical: false)
                        }
                        Text(snapshot?.title ?? snapshot?.url ?? "/workspace")
                            .font(.caption2)
                            .foregroundStyle(Color.white.opacity(0.62))
                            .lineLimit(1)
                    }
                    .layoutPriority(1)

                    Spacer(minLength: 4)

                    Button {
                        store.showVMFullscreenForBotId = nil
                        dismiss()
                        store.openChannelPairing(botId: botId, channel: "whatsapp")
                    } label: {
                        HStack(spacing: 4) {
                            Image(systemName: "qrcode")
                                .font(.caption.weight(.semibold))
                            Text("Channels")
                                .font(.caption.weight(.semibold))
                                .lineLimit(1)
                        }
                        .fixedSize(horizontal: true, vertical: false)
                        .padding(.horizontal, 10)
                        .padding(.vertical, 7)
                        .background(Color.white.opacity(0.14), in: Capsule())
                        .foregroundStyle(.white)
                    }

                    Button {
                        Task { await store.openZedInVM(botId: botId) }
                    } label: {
                        HStack(spacing: 5) {
                            Image(systemName: "macwindow")
                                .font(.caption.weight(.semibold))
                            Text("Open Zed")
                                .font(.caption.weight(.semibold))
                                .lineLimit(1)
                        }
                        .fixedSize(horizontal: true, vertical: false)
                        .padding(.horizontal, 11)
                        .padding(.vertical, 7)
                        .background(Color.white.opacity(0.14), in: Capsule())
                        .foregroundStyle(.white)
                    }

                    Button {
                        Task { await store.refreshVMScreen(botId: botId) }
                    } label: {
                        Image(systemName: "arrow.clockwise")
                            .font(.caption.weight(.bold))
                            .frame(width: 32, height: 32)
                            .background(Color.white.opacity(0.10), in: Circle())
                            .foregroundStyle(.white)
                    }
                    .accessibilityLabel("Refresh VM screen")

                    Button {
                        store.showVMFullscreenForBotId = nil
                        dismiss()
                    } label: {
                        Image(systemName: "xmark")
                            .font(.caption.weight(.bold))
                            .frame(width: 32, height: 32)
                            .background(Color.white.opacity(0.14), in: Circle())
                            .foregroundStyle(.white)
                    }
                    .accessibilityLabel("Exit fullscreen")
                }
                .padding(.horizontal, 14)
                .padding(.vertical, 10)
                .background(Color(red: 0.07, green: 0.08, blue: 0.10))
                .overlay(alignment: .bottom) {
                    Rectangle().fill(Color.white.opacity(0.10)).frame(height: 1)
                }

                // Aspect-fit interactive framebuffer viewport
                GeometryReader { geo in
                    let vmW = Double(snapshot?.width ?? CloudVMPointerMath.defaultScreenWidth)
                    let vmH = Double(snapshot?.height ?? CloudVMPointerMath.defaultScreenHeight)

                    ZStack {
                        Color.black

                        if let b64 = snapshot?.imageB64,
                           let data = Data(base64Encoded: b64),
                           let uiImage = UIImage(data: data) {
                            Image(uiImage: uiImage)
                                .resizable()
                                .aspectRatio(contentMode: .fit)
                                .frame(width: geo.size.width, height: geo.size.height)
                        } else {
                            VStack(spacing: 10) {
                                Image(systemName: "display")
                                    .font(.largeTitle)
                                    .foregroundStyle(Color.white.opacity(0.45))
                                Text("Waiting for Cloud microVM framebuffer...")
                                    .font(.caption)
                                    .foregroundStyle(Color.white.opacity(0.65))
                            }
                        }

                        if let ring = tapRingPoint {
                            Circle()
                                .stroke(Color(red: 0.063, green: 0.725, blue: 0.506), lineWidth: 2.5)
                                .background(Circle().fill(Color(red: 0.063, green: 0.725, blue: 0.506).opacity(0.22)))
                                .frame(width: 24, height: 24)
                                .position(ring)
                                .allowsHitTesting(false)
                        }

                        if store.vmInputInFlight[botId] == true {
                            VStack {
                                HStack {
                                    Spacer()
                                    Text("Sending click...")
                                        .font(.caption2.weight(.semibold))
                                        .padding(.horizontal, 10)
                                        .padding(.vertical, 5)
                                        .background(Color.black.opacity(0.78), in: Capsule())
                                        .overlay(Capsule().stroke(Color(red: 0.063, green: 0.725, blue: 0.506), lineWidth: 1))
                                        .foregroundStyle(Color(red: 0.65, green: 0.95, blue: 0.82))
                                        .padding(12)
                                }
                                Spacer()
                            }
                            .allowsHitTesting(false)
                        }

                        if let badge = lastTapBadge {
                            VStack {
                                Spacer()
                                Text(badge)
                                    .font(.system(.caption2, design: .monospaced).weight(.semibold))
                                    .padding(.horizontal, 10)
                                    .padding(.vertical, 5)
                                    .background(Color.black.opacity(0.75), in: Capsule())
                                    .overlay(Capsule().stroke(Color.white.opacity(0.22), lineWidth: 1))
                                    .foregroundStyle(.white)
                                    .padding(.bottom, 12)
                            }
                        }
                    }
                    .contentShape(Rectangle())
                    .gesture(
                        SpatialTapGesture()
                            .onEnded { value in
                                let loc = value.location
                                guard let mapped = CloudVMPointerMath.scaleCloudVMPointerContain(
                                    localX: Double(loc.x),
                                    localY: Double(loc.y),
                                    renderedWidth: Double(geo.size.width),
                                    renderedHeight: Double(geo.size.height),
                                    vmWidth: vmW,
                                    vmHeight: vmH
                                ) else {
                                    lastTapBadge = "Ignored letterbox tap"
                                    return
                                }
                                store.vmTakeoverActive[botId] = true
                                tapRingPoint = loc
                                tapRingTask?.cancel()
                                tapRingTask = Task {
                                    try? await Task.sleep(for: .milliseconds(450))
                                    if !Task.isCancelled { tapRingPoint = nil }
                                }
                                lastTapBadge = "Click -> (\(mapped.x), \(mapped.y))"
                                Task { await store.sendVMTap(botId: botId, point: mapped) }
                            }
                    )
                }

                // Bottom interactive control dock
                VStack(spacing: 10) {
                    // Quick control row
                    HStack(spacing: 8) {
                        Button {
                            store.vmTakeoverActive[botId] = !takingOver
                        } label: {
                            Label(
                                takingOver ? "Give back" : "Take over",
                                systemImage: takingOver ? "hand.raised.slash.fill" : "hand.tap.fill"
                            )
                            .font(.caption.weight(.semibold))
                            .padding(.horizontal, 12)
                            .padding(.vertical, 8)
                            .background(takingOver ? palette.warnBg.swiftUIColor : Color.white, in: Capsule())
                            .foregroundStyle(takingOver ? palette.warnInk.swiftUIColor : Color.black)
                        }

                        ScrollView(.horizontal, showsIndicators: false) {
                            HStack(spacing: 6) {
                                ForEach(["Escape", "Return", "Tab", "BackSpace"], id: \.self) { keyName in
                                    Button(keyName == "Return" ? "Enter" : keyName) {
                                        Task { await store.sendVMKey(botId: botId, key: keyName) }
                                    }
                                    .font(.system(.caption2, design: .monospaced).weight(.semibold))
                                    .padding(.horizontal, 10)
                                    .padding(.vertical, 7)
                                    .background(Color.white.opacity(0.10), in: RoundedRectangle(cornerRadius: 8))
                                    .foregroundStyle(.white)
                                }
                            }
                        }

                        Button {
                            Task { await store.toggleVMPower(botId: botId) }
                        } label: {
                            Image(systemName: vm?.isAwake == true ? "pause.fill" : "play.fill")
                                .font(.caption.weight(.bold))
                                .frame(width: 34, height: 32)
                                .background(Color.white.opacity(0.12), in: RoundedRectangle(cornerRadius: 8))
                                .foregroundStyle(.white)
                        }
                    }

                    // Type or navigate bar
                    HStack(spacing: 8) {
                        TextField("Type text or https:// URL into Cloud VM...", text: $inputDraft)
                            .textInputAutocapitalization(.never)
                            .autocorrectionDisabled()
                            .font(.subheadline)
                            .foregroundStyle(.white)
                            .padding(.horizontal, 12)
                            .padding(.vertical, 9)
                            .background(Color.white.opacity(0.08), in: RoundedRectangle(cornerRadius: 12))
                            .overlay(RoundedRectangle(cornerRadius: 12).stroke(Color.white.opacity(0.14), lineWidth: 1))

                        Button("Send") {
                            let val = inputDraft
                            inputDraft = ""
                            Task { await store.sendVMTypeOrNavigate(botId: botId, text: val) }
                        }
                        .font(.caption.weight(.semibold))
                        .padding(.horizontal, 14)
                        .padding(.vertical, 10)
                        .background(Color.white, in: RoundedRectangle(cornerRadius: 12))
                        .foregroundStyle(.black)
                        .disabled(inputDraft.trimmingCharacters(in: .whitespaces).isEmpty)
                    }
                }
                .padding(.horizontal, 14)
                .padding(.vertical, 12)
                .background(Color(red: 0.07, green: 0.08, blue: 0.10))
                .overlay(alignment: .top) {
                    Rectangle().fill(Color.white.opacity(0.10)).frame(height: 1)
                }
            }
        }
        .task {
            store.vmTakeoverActive[botId] = true
            await store.refreshVMScreen(botId: botId)
        }
    }
}
