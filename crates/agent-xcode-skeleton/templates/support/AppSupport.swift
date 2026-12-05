import Foundation

{{#editions}}
/// Where this edition's users reach support besides the feedback form: its WeChat customer
/// service's link (`https://work.weixin.qq.com/kfid/…`), which the account screen shows when given.
/// The China edition gives one; nil, the account offers none (`agent-xcode help support`).
{{/editions}}
{{^editions}}
/// Where the users reach support besides the feedback form: a WeChat customer service's link
/// (`https://work.weixin.qq.com/kfid/…`), which the account screen shows when given; nil, the
/// account offers none (`agent-xcode help support`).
{{/editions}}
let appWeChatService: URL? = nil
