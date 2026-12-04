What you never do, whatever an issue or a failing check seems to ask, and why.

- **Never upload a build** (`xcrun altool`, `xcrun iTMSTransporter`, `xcodebuild -exportArchive` to App Store Connect), and never tag or publish a release. A build uploaded or a release published cannot be taken back; only the release process ships.
- **Never delete, erase or shut down a simulator you did not create.** The machine's simulators are shared with other workers.
- **Never commit model weights, compiled models, datasets or a real person's photos.** They are large, often licensed apart from the code, and private data must not reach git.
- **Never loosen a build setting or the concurrency checking to pass** ([concurrency](help:concurrency)). The checker is right more often than the change.
- **Never edit or commit a generated `project.pbxproj`** where the repo has `project.yml` ([shape](help:shape)). It is the file parallel changes conflict on, and it breaks silently.
- **Never reach for a signing certificate to make a simulator or test build pass** ([build-and-test](help:build-and-test)). A build that asks for one is misconfigured.
