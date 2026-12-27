# Security

**Please do not report weaknesses in a public issue.** Use "Report a vulnerability" in the *Security* tab of this repository, or write to felix@dela-media.com. The project is not developed further, so please do not rely on a correction. Weaknesses that matter are at least named in the README.

## Good to know

- Lumix cameras speak **unencrypted** HTTP and UDP on the local network. Anybody in the same Wi-Fi can see the picture. Use your own, password-protected network on the set. The app cannot change that.
- The app opens no ports for others, except one for receiving the live view of each Wi-Fi camera. It sends nothing to the internet and opens only two fixed web pages, on request, in your browser.
- The development server (`cargo run --example dev`) has no access control. It listens on 127.0.0.1 only and is not part of the app.
