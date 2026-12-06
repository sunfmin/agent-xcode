import Foundation
import Observation

/// The signed-in user's messages, as the screens see them: support's replies and the backend's own
/// messages, newest first, and how many they have not read. The backend holds whether each was
/// read, so it is the same on each of the user's devices (`agent-xcode help support`).
@MainActor
@Observable
public final class Inbox {
    public private(set) var messages: [SupportMessage] = []
    /// Why the last refresh or read failed; nil after one that did not.
    public private(set) var failure: (any Error)?

    @ObservationIgnored private var server: (any SupportServer)?

    public init() {}

    /// How many messages the user has not read.
    public var unread: Int { messages.count(where: { !$0.read }) }

    /// Keeps the messages of `account`'s user while the calling task runs, as `start(server:every:)`.
    public func start(for account: Account, every interval: Duration = .seconds(300)) async {
        guard case .signedIn = account.state else { return }
        await start(server: account.client, every: interval)
    }

    /// Keeps the messages `server` holds, asked again each `interval`, until the calling task is
    /// cancelled (the user signed out); cancelled, it forgets them.
    public func start(server: any SupportServer, every interval: Duration = .seconds(300)) async {
        self.server = server
        while !Task.isCancelled {
            await refresh()
            try? await Task.sleep(for: interval)
        }
        self.server = nil
        messages = []
        failure = nil
    }

    /// The messages, as the backend holds them now.
    public func refresh() async {
        await take { _ in }
    }

    /// Marks `message` read, once the backend has recorded it: refused, it stays unread.
    public func read(_ message: SupportMessage) async {
        guard !message.read else { return }
        await take { try await $0.markRead(message.id) }
    }

    /// Does `first` with the server, then takes its messages as it holds them now; or keeps why
    /// either failed.
    private func take(after first: (any SupportServer) async throws -> Void) async {
        guard let server else { return }
        do {
            try await first(server)
            messages = try await server.inbox().reversed()
            failure = nil
        } catch {
            failure = error
        }
    }
}
