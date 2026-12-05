// The product WechatOpenSDK: Tencent's binary, and the system libraries it links. An app imports
// `WechatOpenSDK` itself; this module only carries the SDK and its linker settings, since a binary
// target cannot name them (`agent-xcode help accounts`).
#if os(iOS)
@_exported import WechatOpenSDK
#endif
