import SwiftUI
import {{Name}}Kit

/// An edition's compliance page: its filing number, the models its AI features call and their
/// filing numbers, the third-party SDKs it links, the personal information it collects, and the
/// third parties that receive some; each list what the declarations hold, never written here
/// (`agent-xcode help compliance`).
struct ComplianceScreen: View {
    let compliance: ComplianceInfo

    var body: some View {
        PrivacyPage {
            Text(.compliance)
                .font(.largeTitle.bold())
                .accessibilityIdentifier("compliance.title")
            Text(.complianceFiling(compliance.appFiling))
                .accessibilityIdentifier("compliance.filing")
            section(.complianceModels, id: "models", empty: compliance.models.isEmpty) {
                ForEach(compliance.models) { model in
                    entry(model.name) { Text(.complianceModelFiling(model.filing)) }
                }
            }
            section(.complianceSDKs, id: "sdks", empty: compliance.sdks.isEmpty) {
                ForEach(compliance.sdks) { sdk in
                    entry(sdk.name) {
                        Text(.complianceDeveloper(sdk.developer))
                        Text(.complianceVersion(sdk.version))
                        Text(sdk.purpose)
                        if !sdk.collects.isEmpty { Text(.complianceCollects(kinds(sdk.collects))) }
                        if let policy = URL(string: sdk.privacyPolicy) {
                            Link(destination: policy) { Text(.privacyPolicy).frame(minHeight: 44) }
                        }
                    }
                }
            }
            section(.complianceCollected, id: "collected", empty: compliance.collected.isEmpty) {
                ForEach(compliance.collected) { item in
                    entry(item.name) {
                        Text(item.description)
                        Text(.complianceKept(item.retentionDays))
                    }
                }
            }
            section(.complianceShared, id: "shared", empty: compliance.shared.isEmpty) {
                ForEach(compliance.shared) { sdk in
                    entry(sdk.developer) { Text(.complianceCollects(kinds(sdk.collects))) }
                }
            }
        }
    }

    /// A list of the page under `title`, saying none when `empty`.
    private func section(
        _ title: LocalizedStringResource, id: String, empty: Bool, @ViewBuilder content: () -> some View
    ) -> some View {
        VStack(alignment: .leading, spacing: 12) {
            Text(title)
                .font(.title2.bold())
                .accessibilityIdentifier("compliance.\(id)")
            if empty {
                Text(.complianceNone).foregroundStyle(.secondary)
            }
            content()
        }
    }

    /// One entry of a list: its name, then what is said of it.
    private func entry(_ name: String, @ViewBuilder details: () -> some View) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(name).font(.headline)
            details().font(.callout).foregroundStyle(.secondary)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    /// The kinds of data `collects` names, as the declarations write them, joined.
    private func kinds(_ collects: [String]) -> String {
        collects.map { $0.replacingOccurrences(of: "_", with: " ") }.joined(separator: ", ")
    }
}

/// The privacy settings' way to the compliance page, when the edition has one.
struct ComplianceLink: View {
    let compliance: ComplianceInfo?
    @State private var showing = false

    var body: some View {
        if let compliance {
            Button { showing = true } label: {
                Text(.compliance).frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
            }
            .buttonStyle(.borderless)
            .accessibilityIdentifier("privacy.compliance")
            .sheet(isPresented: $showing) {
                NavigationStack {
                    ComplianceScreen(compliance: compliance)
                        .toolbar {
                            ToolbarItem(placement: .confirmationAction) {
                                Button { showing = false } label: { Text(.done) }
                            }
                        }
                }
            }
        }
    }
}

#Preview { ComplianceScreen(compliance: appCompliance ?? ComplianceInfo(edition: nil, appFiling: "", models: [])) }
