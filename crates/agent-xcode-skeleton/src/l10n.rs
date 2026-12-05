//! The String Catalog `--with l10n` seeds, `Apps/Shared/Localizable.xcstrings`:
//! each word the skeleton's screens show, as a key, translated into each
//! language the app chose. The catalog is then the app's own, and the one
//! home of its words and of its languages.

use agent_xcode_core::{Fault, Refusal};

use crate::fault;

/// Each key of the seeded catalog the languages translate, and the choices
/// it is written for (all of them; `a|b`, either): the views name each by
/// the symbol Xcode generates from it, `.addOne`.
const KEYS: [(&str, &[&str]); 45] = [
    ("addOne", &[]),
    ("count", &[]),
    ("countMenu", &["macos"]),
    ("quit", &["macos", "native"]),
    ("removeOne", &[]),
    ("agree", &["consent"]),
    ("consentAI", &["consent"]),
    ("consentBody", &["consent"]),
    ("consentTitle", &["consent"]),
    ("decline", &["consent"]),
    ("privacy", &["consent"]),
    ("privacyPolicy", &["consent|purchase"]),
    ("terms", &["consent|purchase"]),
    ("withdraw", &["consent"]),
    ("account", &["auth"]),
    ("cancel", &["auth"]),
    ("deleteAccount", &["auth"]),
    ("deleteConfirm", &["auth"]),
    ("deleteContinue", &["auth"]),
    ("deleteFailed", &["auth"]),
    ("deleteForever", &["auth"]),
    ("deleteSubscription", &["auth"]),
    ("deleted", &["auth"]),
    ("done", &["auth"]),
    ("signInAnonymous", &["auth"]),
    ("signInBody", &["auth"]),
    ("signInFailed", &["auth"]),
    ("signInGoogle", &["auth"]),
    ("signInTitle", &["auth"]),
    ("signOut", &["auth"]),
    ("bindPhone", &["auth-cn"]),
    ("bindPhoneBody", &["auth-cn"]),
    ("bindPhoneTitle", &["auth-cn"]),
    ("phoneCode", &["auth-cn"]),
    ("phoneNumber", &["auth-cn"]),
    ("phoneResendIn", &["auth-cn"]),
    ("phoneSendCode", &["auth-cn"]),
    ("phoneSignIn", &["auth-cn"]),
    ("phoneTooSoon", &["auth-cn"]),
    ("signInWeChat", &["auth-cn"]),
    ("manageSubscription", &["purchase"]),
    ("paywallBody", &["purchase"]),
    ("paywallTitle", &["purchase"]),
    ("restorePurchases", &["purchase"]),
    ("subscription", &["purchase"]),
];

/// The key holding the app's name, the same in each language, and the
/// choices it is written for.
const NAME: (&str, &[&str]) = ("appName", &["macos", "native"]);

/// Each language agent-xcode has the skeleton's words in, by the code
/// Apple's platforms name it, and those words in [`KEYS`]' order.
pub const LANGUAGES: [(&str, [&str; 45]); 10] = [
    (
        "en",
        [
            "Add one",
            "Count: %lld",
            "Count",
            "Quit %@",
            "Remove one",
            "Agree and continue",
            "Send the photos I choose to %@ for AI processing",
            "Your counts stay on this device. If you agree, the app also sends diagnostics and usage data so that we can improve it.",
            "Your privacy",
            "Not now",
            "Privacy",
            "Privacy Policy",
            "Terms of Use",
            "Withdraw consent",
            "Account",
            "Cancel",
            "Delete account",
            "Delete your account and everything it holds? This cannot be undone.",
            "Continue",
            "Your account could not be deleted. Try again later.",
            "Delete for good",
            "Deleting your account does not cancel a subscription. Cancel it first in your Apple Account’s subscriptions.",
            "Your account has been deleted.",
            "Done",
            "Continue without an account",
            "Sign in to keep your counts safe and use them on your other devices.",
            "Signing in did not work. Try again.",
            "Continue with Google",
            "Sign in",
            "Sign out",
            "Add phone number",
            "Every account needs a phone number. Add yours to go on.",
            "Add your phone number",
            "Verification code",
            "Phone number",
            "Send again in %llds",
            "Send code",
            "Sign in with the code",
            "Too many codes asked for. Try again in %llds.",
            "Continue with WeChat",
            "Manage subscription",
            "Count without limits on all your devices. Cancel anytime in your Apple Account’s subscriptions.",
            "Unlock everything",
            "Restore purchases",
            "Subscription",
        ],
    ),
    (
        "de",
        [
            "Eins hinzufügen",
            "Anzahl: %lld",
            "Anzahl",
            "%@ beenden",
            "Eins entfernen",
            "Zustimmen und fortfahren",
            "Ausgewählte Fotos zur KI-Verarbeitung an %@ senden",
            "Deine Zählungen bleiben auf diesem Gerät. Wenn du zustimmst, sendet die App außerdem Diagnose- und Nutzungsdaten, damit wir sie verbessern können.",
            "Deine Privatsphäre",
            "Jetzt nicht",
            "Datenschutz",
            "Datenschutzerklärung",
            "Nutzungsbedingungen",
            "Einwilligung widerrufen",
            "Konto",
            "Abbrechen",
            "Konto löschen",
            "Dein Konto und alles darin löschen? Das lässt sich nicht rückgängig machen.",
            "Weiter",
            "Dein Konto konnte nicht gelöscht werden. Versuche es später erneut.",
            "Endgültig löschen",
            "Das Löschen deines Kontos kündigt kein Abo. Kündige es zuerst in den Abos deines Apple Accounts.",
            "Dein Konto wurde gelöscht.",
            "Fertig",
            "Ohne Konto fortfahren",
            "Melde dich an, um deine Zählungen zu sichern und auf deinen anderen Geräten zu nutzen.",
            "Die Anmeldung hat nicht geklappt. Versuche es erneut.",
            "Mit Google fortfahren",
            "Anmelden",
            "Abmelden",
            "Telefonnummer hinzufügen",
            "Jedes Konto braucht eine Telefonnummer. Füge deine hinzu, um fortzufahren.",
            "Füge deine Telefonnummer hinzu",
            "Bestätigungscode",
            "Telefonnummer",
            "Erneut senden in %lld s",
            "Code senden",
            "Mit dem Code anmelden",
            "Zu viele Codes angefordert. Versuche es in %lld s erneut.",
            "Mit WeChat fortfahren",
            "Abo verwalten",
            "Zähle ohne Grenzen auf all deinen Geräten. Jederzeit in den Abos deines Apple Accounts kündbar.",
            "Alles freischalten",
            "Käufe wiederherstellen",
            "Abo",
        ],
    ),
    (
        "es",
        [
            "Añadir uno",
            "Cantidad: %lld",
            "Cantidad",
            "Salir de %@",
            "Quitar uno",
            "Aceptar y continuar",
            "Enviar las fotos que elija a %@ para procesarlas con IA",
            "Tus recuentos se quedan en este dispositivo. Si aceptas, la app también envía datos de diagnóstico y de uso para que podamos mejorarla.",
            "Tu privacidad",
            "Ahora no",
            "Privacidad",
            "Política de privacidad",
            "Condiciones de uso",
            "Retirar el consentimiento",
            "Cuenta",
            "Cancelar",
            "Eliminar cuenta",
            "¿Eliminar tu cuenta y todo lo que contiene? No se puede deshacer.",
            "Continuar",
            "No se pudo eliminar tu cuenta. Inténtalo más tarde.",
            "Eliminar para siempre",
            "Eliminar tu cuenta no cancela una suscripción. Cancélala primero en las suscripciones de tu cuenta de Apple.",
            "Tu cuenta se ha eliminado.",
            "Listo",
            "Continuar sin cuenta",
            "Inicia sesión para guardar tus recuentos y usarlos en tus otros dispositivos.",
            "No se pudo iniciar sesión. Inténtalo de nuevo.",
            "Continuar con Google",
            "Iniciar sesión",
            "Cerrar sesión",
            "Añadir número de teléfono",
            "Toda cuenta necesita un número de teléfono. Añade el tuyo para continuar.",
            "Añade tu número de teléfono",
            "Código de verificación",
            "Número de teléfono",
            "Reenviar en %lld s",
            "Enviar código",
            "Iniciar sesión con el código",
            "Demasiados códigos solicitados. Inténtalo de nuevo en %lld s.",
            "Continuar con WeChat",
            "Gestionar suscripción",
            "Cuenta sin límites en todos tus dispositivos. Cancela cuando quieras en las suscripciones de tu cuenta de Apple.",
            "Desbloquéalo todo",
            "Restaurar compras",
            "Suscripción",
        ],
    ),
    (
        "fr",
        [
            "Ajouter un",
            "Nombre : %lld",
            "Nombre",
            "Quitter %@",
            "Retirer un",
            "Accepter et continuer",
            "Envoyer les photos choisies à %@ pour un traitement par IA",
            "Vos comptes restent sur cet appareil. Si vous acceptez, l’app envoie aussi des données de diagnostic et d’utilisation pour que nous puissions l’améliorer.",
            "Votre confidentialité",
            "Pas maintenant",
            "Confidentialité",
            "Politique de confidentialité",
            "Conditions d’utilisation",
            "Retirer le consentement",
            "Compte",
            "Annuler",
            "Supprimer le compte",
            "Supprimer votre compte et tout ce qu’il contient ? Cette action est irréversible.",
            "Continuer",
            "Votre compte n’a pas pu être supprimé. Réessayez plus tard.",
            "Supprimer définitivement",
            "Supprimer votre compte n’annule pas un abonnement. Annulez-le d’abord dans les abonnements de votre compte Apple.",
            "Votre compte a été supprimé.",
            "OK",
            "Continuer sans compte",
            "Connectez-vous pour sauvegarder vos comptes et les utiliser sur vos autres appareils.",
            "La connexion a échoué. Réessayez.",
            "Continuer avec Google",
            "Se connecter",
            "Se déconnecter",
            "Ajouter un numéro de téléphone",
            "Chaque compte a besoin d’un numéro de téléphone. Ajoutez le vôtre pour continuer.",
            "Ajoutez votre numéro de téléphone",
            "Code de vérification",
            "Numéro de téléphone",
            "Renvoyer dans %lld s",
            "Envoyer le code",
            "Se connecter avec le code",
            "Trop de codes demandés. Réessayez dans %lld s.",
            "Continuer avec WeChat",
            "Gérer l’abonnement",
            "Comptez sans limites sur tous vos appareils. Résiliez à tout moment dans les abonnements de votre compte Apple.",
            "Tout débloquer",
            "Restaurer les achats",
            "Abonnement",
        ],
    ),
    (
        "it",
        [
            "Aggiungi uno",
            "Conteggio: %lld",
            "Conteggio",
            "Esci da %@",
            "Rimuovi uno",
            "Accetta e continua",
            "Invia le foto che scelgo a %@ per l’elaborazione con IA",
            "I tuoi conteggi restano su questo dispositivo. Se accetti, l’app invia anche dati di diagnostica e di utilizzo per permetterci di migliorarla.",
            "La tua privacy",
            "Non ora",
            "Privacy",
            "Informativa sulla privacy",
            "Condizioni d’uso",
            "Revoca il consenso",
            "Account",
            "Annulla",
            "Elimina account",
            "Eliminare il tuo account e tutto ciò che contiene? L’operazione non può essere annullata.",
            "Continua",
            "Non è stato possibile eliminare il tuo account. Riprova più tardi.",
            "Elimina definitivamente",
            "L’eliminazione dell’account non annulla un abbonamento. Annullalo prima negli abbonamenti del tuo Account Apple.",
            "Il tuo account è stato eliminato.",
            "Fine",
            "Continua senza account",
            "Accedi per salvare i tuoi conteggi e usarli sugli altri tuoi dispositivi.",
            "Accesso non riuscito. Riprova.",
            "Continua con Google",
            "Accedi",
            "Esci",
            "Aggiungi numero di telefono",
            "Ogni account ha bisogno di un numero di telefono. Aggiungi il tuo per continuare.",
            "Aggiungi il tuo numero di telefono",
            "Codice di verifica",
            "Numero di telefono",
            "Invia di nuovo tra %lld s",
            "Invia codice",
            "Accedi con il codice",
            "Troppi codici richiesti. Riprova tra %lld s.",
            "Continua con WeChat",
            "Gestisci abbonamento",
            "Conta senza limiti su tutti i tuoi dispositivi. Annulla quando vuoi negli abbonamenti del tuo Account Apple.",
            "Sblocca tutto",
            "Ripristina acquisti",
            "Abbonamento",
        ],
    ),
    (
        "ja",
        [
            "1つ追加",
            "カウント: %lld",
            "カウント",
            "%@を終了",
            "1つ削除",
            "同意して続ける",
            "選んだ写真を AI 処理のために %@ に送信する",
            "カウントはこのデバイスに保存されます。同意すると、改善のために診断データと使用状況データも送信されます。",
            "あなたのプライバシー",
            "今はしない",
            "プライバシー",
            "プライバシーポリシー",
            "利用規約",
            "同意を撤回",
            "アカウント",
            "キャンセル",
            "アカウントを削除",
            "アカウントとそのすべてのデータを削除しますか？この操作は取り消せません。",
            "続ける",
            "アカウントを削除できませんでした。後でもう一度お試しください。",
            "完全に削除",
            "アカウントを削除してもサブスクリプションは解約されません。先に Apple アカウントのサブスクリプションで解約してください。",
            "アカウントを削除しました。",
            "完了",
            "アカウントなしで続ける",
            "サインインすると、カウントを保護して他のデバイスでも使えます。",
            "サインインできませんでした。もう一度お試しください。",
            "Google で続ける",
            "サインイン",
            "サインアウト",
            "電話番号を追加",
            "すべてのアカウントに電話番号が必要です。続けるには番号を登録してください。",
            "電話番号を登録",
            "確認コード",
            "電話番号",
            "%lld秒後に再送信",
            "コードを送信",
            "コードでサインイン",
            "コードのリクエストが多すぎます。%lld秒後にもう一度お試しください。",
            "WeChatで続ける",
            "サブスクリプションを管理",
            "すべてのデバイスで無制限にカウント。Apple アカウントのサブスクリプションからいつでも解約できます。",
            "すべての機能を解放",
            "購入を復元",
            "サブスクリプション",
        ],
    ),
    (
        "ko",
        [
            "하나 추가",
            "개수: %lld",
            "개수",
            "%@ 종료",
            "하나 제거",
            "동의하고 계속",
            "선택한 사진을 AI 처리를 위해 %@(으)로 전송",
            "개수는 이 기기에만 저장됩니다. 동의하면 앱 개선을 위해 진단 및 사용 데이터도 전송됩니다.",
            "개인정보 보호",
            "나중에",
            "개인정보",
            "개인정보 처리방침",
            "이용약관",
            "동의 철회",
            "계정",
            "취소",
            "계정 삭제",
            "계정과 계정의 모든 데이터를 삭제할까요? 되돌릴 수 없습니다.",
            "계속",
            "계정을 삭제하지 못했습니다. 나중에 다시 시도하세요.",
            "영구 삭제",
            "계정을 삭제해도 구독은 취소되지 않습니다. 먼저 Apple 계정의 구독에서 취소하세요.",
            "계정이 삭제되었습니다.",
            "완료",
            "계정 없이 계속",
            "로그인하면 개수를 안전하게 보관하고 다른 기기에서도 사용할 수 있습니다.",
            "로그인하지 못했습니다. 다시 시도하세요.",
            "Google로 계속",
            "로그인",
            "로그아웃",
            "전화번호 추가",
            "모든 계정에는 전화번호가 필요합니다. 계속하려면 전화번호를 추가하세요.",
            "전화번호를 추가하세요",
            "인증 코드",
            "전화번호",
            "%lld초 후 다시 보내기",
            "코드 보내기",
            "코드로 로그인",
            "코드를 너무 많이 요청했습니다. %lld초 후 다시 시도하세요.",
            "WeChat으로 계속하기",
            "구독 관리",
            "모든 기기에서 제한 없이 세어 보세요. Apple 계정의 구독에서 언제든지 취소할 수 있습니다.",
            "모든 기능 잠금 해제",
            "구매 복원",
            "구독",
        ],
    ),
    (
        "ms",
        [
            "Tambah satu",
            "Kiraan: %lld",
            "Kiraan",
            "Keluar dari %@",
            "Buang satu",
            "Setuju dan teruskan",
            "Hantar foto yang saya pilih kepada %@ untuk pemprosesan AI",
            "Kiraan anda kekal pada peranti ini. Jika anda setuju, apl juga menghantar data diagnostik dan penggunaan supaya kami dapat memperbaikinya.",
            "Privasi anda",
            "Bukan sekarang",
            "Privasi",
            "Dasar Privasi",
            "Terma Penggunaan",
            "Tarik balik persetujuan",
            "Akaun",
            "Batal",
            "Padam akaun",
            "Padam akaun anda dan semua kandungannya? Tindakan ini tidak boleh dibuat asal.",
            "Teruskan",
            "Akaun anda tidak dapat dipadam. Cuba lagi kemudian.",
            "Padam selama-lamanya",
            "Memadam akaun anda tidak membatalkan langganan. Batalkannya dahulu dalam langganan Akaun Apple anda.",
            "Akaun anda telah dipadam.",
            "Selesai",
            "Teruskan tanpa akaun",
            "Daftar masuk untuk menyimpan kiraan anda dengan selamat dan menggunakannya pada peranti lain.",
            "Daftar masuk tidak berjaya. Cuba lagi.",
            "Teruskan dengan Google",
            "Daftar masuk",
            "Daftar keluar",
            "Tambah nombor telefon",
            "Setiap akaun memerlukan nombor telefon. Tambah nombor anda untuk meneruskan.",
            "Nombor telefon anda",
            "Kod pengesahan",
            "Nombor telefon",
            "Hantar semula dalam %lld s",
            "Hantar kod",
            "Log masuk dengan kod",
            "Terlalu banyak kod diminta. Cuba lagi dalam %lld s.",
            "Teruskan dengan WeChat",
            "Urus langganan",
            "Kira tanpa had pada semua peranti anda. Batalkan bila-bila masa dalam langganan Akaun Apple anda.",
            "Buka semua ciri",
            "Pulihkan pembelian",
            "Langganan",
        ],
    ),
    (
        "zh-Hans",
        [
            "加一",
            "计数：%lld",
            "计数",
            "退出 %@",
            "减一",
            "同意并继续",
            "将我选择的照片发送给 %@ 进行 AI 处理",
            "你的计数只保存在本设备上。如果你同意，App 还会发送诊断和使用数据，以便我们改进它。",
            "你的隐私",
            "暂不同意",
            "隐私",
            "隐私政策",
            "用户协议",
            "撤回同意",
            "账户",
            "取消",
            "删除账户",
            "要删除你的账户及其中的所有数据吗？此操作无法撤销。",
            "继续",
            "无法删除你的账户。请稍后再试。",
            "永久删除",
            "删除账户不会取消订阅。请先在 Apple 账户的订阅中取消。",
            "你的账户已删除。",
            "完成",
            "不登录继续使用",
            "登录后可保存你的计数，并在其他设备上使用。",
            "登录失败。请重试。",
            "使用 Google 继续",
            "登录",
            "退出登录",
            "绑定手机号",
            "每个账号都需要一个手机号，添加后才能继续。",
            "绑定你的手机号",
            "验证码",
            "手机号",
            "%lld 秒后重新发送",
            "发送验证码",
            "用验证码登录",
            "获取验证码过于频繁，请在 %lld 秒后再试。",
            "微信登录",
            "管理订阅",
            "在你的所有设备上无限计数。可随时在 Apple 账户的订阅中取消。",
            "解锁全部功能",
            "恢复购买",
            "订阅",
        ],
    ),
    (
        "zh-Hant",
        [
            "加一",
            "計數：%lld",
            "計數",
            "結束 %@",
            "減一",
            "同意並繼續",
            "將我選擇的照片傳送給 %@ 進行 AI 處理",
            "你的計數只儲存在本裝置上。如果你同意，App 也會傳送診斷和使用資料，以便我們改進它。",
            "你的隱私",
            "暫不同意",
            "隱私",
            "隱私權政策",
            "使用條款",
            "撤回同意",
            "帳號",
            "取消",
            "刪除帳號",
            "要刪除你的帳號及其中的所有資料嗎？此動作無法復原。",
            "繼續",
            "無法刪除你的帳號。請稍後再試。",
            "永久刪除",
            "刪除帳號不會取消訂閱。請先在 Apple 帳號的訂閱項目中取消。",
            "你的帳號已刪除。",
            "完成",
            "不登入繼續使用",
            "登入後可保存你的計數，並在其他裝置上使用。",
            "登入失敗。請再試一次。",
            "使用 Google 繼續",
            "登入",
            "登出",
            "綁定手機號碼",
            "每個帳號都需要一個手機號碼，加入後才能繼續。",
            "綁定你的手機號碼",
            "驗證碼",
            "手機號碼",
            "%lld 秒後重新傳送",
            "傳送驗證碼",
            "使用驗證碼登入",
            "取得驗證碼過於頻繁，請在 %lld 秒後再試。",
            "使用微信登入",
            "管理訂閱",
            "在你所有的裝置上無限計數。可隨時在 Apple 帳號的訂閱項目中取消。",
            "解鎖全部功能",
            "回復購買",
            "訂閱",
        ],
    ),
];

/// Each key of the seeded catalog written for `capability` and nothing
/// else, alone or as one of its either-ors, in [`KEYS`]' order.
pub(crate) fn keys_of(capability: &str) -> Vec<&'static str> {
    let mut keys = Vec::new();
    for (key, needs) in KEYS {
        if let [only] = needs
            && only.split('|').any(|one| one == capability)
        {
            keys.push(key);
        }
    }
    keys
}

/// [`LANGUAGES`]' codes as the manual and a fix write them: `` `en` ``,
/// comma-separated.
pub fn listed() -> String {
    let quoted: Vec<String> = LANGUAGES
        .iter()
        .map(|(code, _)| format!("`{code}`"))
        .collect();
    quoted.join(", ")
}

/// Each language of `list`, comma-separated, the development language
/// first; `en` when it is empty and `l10n` is `chosen`, none when it is not.
/// A fault for each that is none of [`LANGUAGES`] or named twice, and for a
/// list given without `l10n`.
pub(crate) fn languages(list: &str, chosen: bool, faults: &mut Vec<Fault>) -> Vec<&'static str> {
    let fix = format!(
        "give --languages codes from {}, comma-separated, each once, the development language first (Chinese is `zh-Hans` and `zh-Hant`); add any other language in the catalog by hand",
        listed()
    );
    if list.trim().is_empty() {
        return if chosen { vec!["en"] } else { Vec::new() };
    }
    if !chosen {
        faults.push(fault(
            Refusal::BadLanguages,
            format!("--languages is `{list}`, but --with has no `l10n`"),
            "add `l10n` to --with, or leave --languages out",
        ));
        return Vec::new();
    }
    let mut chosen: Vec<&'static str> = Vec::new();
    for name in list.split(',').map(str::trim) {
        match LANGUAGES.iter().find(|(code, _)| *code == name) {
            Some((code, _)) if chosen.contains(code) => faults.push(fault(
                Refusal::BadLanguages,
                format!("--languages names `{name}` twice"),
                &fix,
            )),
            Some((code, _)) => chosen.push(code),
            None => faults.push(fault(
                Refusal::BadLanguages,
                format!("--languages names `{name}`, which agent-xcode has no words for"),
                &fix,
            )),
        }
    }
    chosen
}

/// The catalog of the app called `name`, in `languages` (the first its
/// development language), holding each key whose choices `on` says were
/// made: as Xcode writes it, keys and languages in order, so its first save
/// changes nothing.
pub(crate) fn catalog(name: &str, languages: &[&str], on: &impl Fn(&str) -> bool) -> String {
    let source = languages.first().copied().unwrap_or("en");
    let mut rows: Vec<&(&str, [&str; 45])> = LANGUAGES
        .iter()
        .filter(|(code, _)| languages.contains(code))
        .collect();
    rows.sort_unstable_by_key(|(code, _)| *code);
    let chosen = |needs: &[&str]| needs.iter().all(|choice| choice.split('|').any(on));
    let mut keys: Vec<(&str, Vec<(&str, &str)>)> = Vec::new();
    for (index, (key, needs)) in KEYS.iter().enumerate() {
        if chosen(needs) {
            let words = rows
                .iter()
                .filter_map(|(code, words)| words.get(index).map(|word| (*code, *word)))
                .collect();
            keys.push((key, words));
        }
    }
    if chosen(NAME.1) {
        keys.push((NAME.0, rows.iter().map(|(code, _)| (*code, name)).collect()));
    }
    keys.sort_unstable_by_key(|(key, _)| *key);
    let strings: Vec<String> = keys
        .iter()
        .map(|(key, words)| {
            let units: Vec<String> = words
                .iter()
                .map(|(code, word)| {
                    format!(
                        "        \"{code}\" : {{\n          \"stringUnit\" : {{\n            \"state\" : \"translated\",\n            \"value\" : \"{word}\"\n          }}\n        }}"
                    )
                })
                .collect();
            format!(
                "    \"{key}\" : {{\n      \"extractionState\" : \"manual\",\n      \"localizations\" : {{\n{}\n      }}\n    }}",
                units.join(",\n")
            )
        })
        .collect();
    format!(
        "{{\n  \"sourceLanguage\" : \"{source}\",\n  \"strings\" : {{\n{}\n  }},\n  \"version\" : \"1.0\"\n}}\n",
        strings.join(",\n")
    )
}
