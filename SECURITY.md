# Security

**Found a security problem? Please don't open a public issue.** Report it privately on GitHub:

1. Open this repository's **Security** tab.
2. Click [**Report a vulnerability**](https://github.com/OpenClawLinda/kumijay/security/advisories/new).
3. Say what you did, what happened, and which build you have: `git -C ~/KUMIJAY log -1 --oneline`.

Fixes go into the newest version on `main`, so update first and see whether it is still there. If the original [Kumi](https://github.com/user1303836/kumi) has the same problem, please say so.

**What counts:** a key or sign-in that leaks, another computer or web page that can reach Kumi's panel, a file or web page that makes Kumi do something you didn't ask for, or a change to your Set you didn't ask for.

**Never send** an API key, or anything from the `~/.kumi` folder: `auth.json` holds your sign-ins, and `ui.json` and `panel.html` hold the panel's key while Kumi runs. If a key may have leaked, delete it at your AI service first.
