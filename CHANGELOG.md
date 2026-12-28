# Changelog

## [0.10.2](https://github.com/kainlite/gitops-operator/compare/v0.10.1...v0.10.2) (2026-12-28)


### Bug Fixes

* restore git over SSH and make image checks work with GHCR ([d07e840](https://github.com/kainlite/gitops-operator/commit/d07e8408fbc0f28e6088adc13e426c0d05c5c15c))

## [0.10.1](https://github.com/kainlite/gitops-operator/compare/v0.10.0...v0.10.1) (2026-06-20)


### Features

* multi-container support, annotation type extraction, error-handling hardening ([100970e](https://github.com/kainlite/gitops-operator/commit/100970e34bbc2b3b9c640d11bb808c359f798d4a))

## [0.10.0](https://github.com/kainlite/gitops-operator/compare/v0.9.4...v0.10.0) (2026-06-17)


### ⚠ BREAKING CHANGES

* the /reconcile response shape changed and the public State enum was replaced by ReconcileResult/Action/Status.

### Features

* structured reconcile API, status/health endpoints, and correctness fixes ([39060a9](https://github.com/kainlite/gitops-operator/commit/39060a90becae741dae64d474358062c9638591c))

## [0.9.4](https://github.com/kainlite/gitops-operator/compare/v0.9.3...v0.9.4) (2026-05-03)


### Bug Fixes

* handle prefixed image names and bare-host registry credentials ([b25afcf](https://github.com/kainlite/gitops-operator/commit/b25afcf6e72e1f7d70c2a44eb3ab0d43fe70b34c))

## [0.9.3](https://github.com/kainlite/gitops-operator/compare/v0.9.2...v0.9.3) (2026-03-16)


### Bug Fixes

* trigger CI build after dependabot auto-merge ([dc3dccb](https://github.com/kainlite/gitops-operator/commit/dc3dccbe4ba5ded3efd97026772cbddf3a14515e))

## [0.9.2](https://github.com/kainlite/gitops-operator/compare/v0.9.1...v0.9.2) (2026-03-16)


### Bug Fixes

* prepend registry host to container image when using non-Docker Hub registries ([091f1e8](https://github.com/kainlite/gitops-operator/commit/091f1e85876c380dd59437aeb34317e8e19705cd))

## [0.9.1](https://github.com/kainlite/gitops-operator/compare/v0.9.0...v0.9.1) (2026-03-16)


### Features

* add a debug endpoint to validate inputs ([462f587](https://github.com/kainlite/gitops-operator/commit/462f587fe59f19b5d848991ba675fbba92c54dd9))
* add initial support for the registry observer/checker ([445f300](https://github.com/kainlite/gitops-operator/commit/445f3008c8784565ac2ff2a835818944b3cad98c))
* add json logging ([6b3e455](https://github.com/kainlite/gitops-operator/commit/6b3e45546dd60e1ba678a2b1de7c8df507b6efe1))
* adding workflows ([b19d1ff](https://github.com/kainlite/gitops-operator/commit/b19d1ffd7a9065641bbd2299345f1d93fbfb1da7))
* allow custom branches ([e1597ce](https://github.com/kainlite/gitops-operator/commit/e1597ce07a25d8f9f6724c89eb4b2bc2dd9a7e1c))
* be able to specify the ns of the secret for notifications ([2ba86f9](https://github.com/kainlite/gitops-operator/commit/2ba86f96138d9d24aeafe5a52d5324e4341bcc27))
* Clone concurrently and support short sha ([15ab35d](https://github.com/kainlite/gitops-operator/commit/15ab35d788c063626b80be8be50cfdc45bc7f847))
* initial commit ([6e1d7df](https://github.com/kainlite/gitops-operator/commit/6e1d7dfdc5d2a953a2a34b1a9e6a4df7520acfe2))
* notification optional fields ([8dbda30](https://github.com/kainlite/gitops-operator/commit/8dbda3071881d8bb9fe74027b3faa2259f15e56e))
* process deployments concurrently ([f858260](https://github.com/kainlite/gitops-operator/commit/f858260859d60e100badef48f0e448c4fcd093eb))
* re-structure things ([b9110fe](https://github.com/kainlite/gitops-operator/commit/b9110fe1c2093f82bd0bb099bde94077f6865248))
* switch CI to GHCR, fix dependabot auto-merge, add build status checking ([a4e4dba](https://github.com/kainlite/gitops-operator/commit/a4e4dbacb762f097a58a32fc362087c58e1baf5e))
* upgrade, update, format ([64afcd7](https://github.com/kainlite/gitops-operator/commit/64afcd781b61e11445e467082c6b96f4f77e53ef))
* use secrets instead of a mounted file ([363a895](https://github.com/kainlite/gitops-operator/commit/363a8958002ff9eaa5124ef851f453176637d445))


### Bug Fixes

* 0.28.0 working ([a82a33e](https://github.com/kainlite/gitops-operator/commit/a82a33e22a34f2f39212248fcb3540e077a22bd7))
* a few fixes for dockerhub ([f6ec320](https://github.com/kainlite/gitops-operator/commit/f6ec320570a5c51081101a29772d344f35b3dfbb))
* a few typos ([1e0df53](https://github.com/kainlite/gitops-operator/commit/1e0df53384820cf00b1a2e48c153b22030afa417))
* abort the file update / commit if it is already updated ([190de6c](https://github.com/kainlite/gitops-operator/commit/190de6c60156c77a9a387cf35be9be4feb243ecd))
* add a custom error if the image was already updated ([a57e6e3](https://github.com/kainlite/gitops-operator/commit/a57e6e3a195464a8bbbdc1bff3a6f70ed236154d))
* add cargo metadata ([01c27b7](https://github.com/kainlite/gitops-operator/commit/01c27b74113d0426e32e3fc96aa1e8ef2574bf1f))
* add git to the test image ([1cb9c02](https://github.com/kainlite/gitops-operator/commit/1cb9c028e462dba69b4455dee893023d5ff696f8))
* add some absurd logging ([2e5abdd](https://github.com/kainlite/gitops-operator/commit/2e5abddfa013d372e511b8a1afd50782c207acc9))
* add some tests ([6b3e455](https://github.com/kainlite/gitops-operator/commit/6b3e45546dd60e1ba678a2b1de7c8df507b6efe1))
* avoid updating the repo if the SHA matches ([392b21b](https://github.com/kainlite/gitops-operator/commit/392b21b03714410850cff0ebdc30cd0a6c630a2b))
* binary name ([0286afa](https://github.com/kainlite/gitops-operator/commit/0286afacfad156294e39c03f5702e7d31f8ed712))
* cleaning up merge path ([711f071](https://github.com/kainlite/gitops-operator/commit/711f071e78558501f081eadea463665af9581643))
* cleanup telemetry tests ([c3fced0](https://github.com/kainlite/gitops-operator/commit/c3fced006eaa08299fa0e90b56783a92e4ca5115))
* configure OTLP endpoint to tempo.monitoring by default ([aefd163](https://github.com/kainlite/gitops-operator/commit/aefd163a904fe8abe3ee9867e4f0fdfe86154753))
* craft signature for the bot ([c08e3e7](https://github.com/kainlite/gitops-operator/commit/c08e3e7c097bfc24470c0fb11d97f53ecd907656))
* disable auto-merge for dependabot ([7dcc521](https://github.com/kainlite/gitops-operator/commit/7dcc52138db83c5d1fab7345485d75d28c1a5426))
* disable cache for now and remove typo ([6a7274c](https://github.com/kainlite/gitops-operator/commit/6a7274c0a3924e91c25bd40da92e1aecd6680e8e))
* enable arm64 ([52cabc0](https://github.com/kainlite/gitops-operator/commit/52cabc0a7b6e8f5dfb03221b4688044f405c4bd8))
* fail early if we cannot get the SHA ([a276831](https://github.com/kainlite/gitops-operator/commit/a2768313e38886603668ee067cdec5b40da909fa))
* failing test ([ba60b84](https://github.com/kainlite/gitops-operator/commit/ba60b84ec81b6c52831913153415ee44b56ea3e7))
* filename ([eb8537f](https://github.com/kainlite/gitops-operator/commit/eb8537f90c8f6f6bc108808ab721dbc5d10232b1))
* fix path ([54b82ed](https://github.com/kainlite/gitops-operator/commit/54b82ed223ffe5a48550f0b6c104c04c6607c43e))
* fmt ([c735e19](https://github.com/kainlite/gitops-operator/commit/c735e19beeb2c621e903a3a3975383c3a0715fda))
* fmt and test without skipping the cert check ([ad130bf](https://github.com/kainlite/gitops-operator/commit/ad130bf400ff830a99a18bacf237b795d2bf32fd))
* fmt and testing build process for arm32v7 ([8943ffd](https://github.com/kainlite/gitops-operator/commit/8943ffd78829897e5d1b997345942c08281cbde9))
* format ([593856a](https://github.com/kainlite/gitops-operator/commit/593856a6b59a6ad14da5f0b8d521853a45bef005))
* format ([01200d1](https://github.com/kainlite/gitops-operator/commit/01200d1b705ad7e0b06a27a5662a5dfc51b6176a))
* handle common conflict (naive) ([3c0a882](https://github.com/kainlite/gitops-operator/commit/3c0a88249fb61a0a4f4a65295f42b2dee3963c28))
* handle possible panic ([82253e8](https://github.com/kainlite/gitops-operator/commit/82253e8fa91041cce1b5c71798c3b79ab7d3ae52))
* ignore hooks ([7fc53d4](https://github.com/kainlite/gitops-operator/commit/7fc53d4b7095fe3fdf1695a40ede26f40bab97fe))
* ignore host certificate :skull: :skull_and_crossbones: ([55a7637](https://github.com/kainlite/gitops-operator/commit/55a76370fd2a8cc5a898bae9c56e1ba9a9e58455))
* improve CI reliability and use native ARM64 runners ([5fbbf93](https://github.com/kainlite/gitops-operator/commit/5fbbf939c50a52ce1e5edc228f6f6a88dcea9a98))
* improving logs a bit ([00e42d2](https://github.com/kainlite/gitops-operator/commit/00e42d2b9cb26e124f4cafa9262aeb4b9dfe360f))
* let's keep it simple ([1829aa3](https://github.com/kainlite/gitops-operator/commit/1829aa3e801e37788265e391ddf9b9a6279cd0f8))
* let's try the manifest again ([15e5854](https://github.com/kainlite/gitops-operator/commit/15e5854c18f8cf0366c973ef29b35284271fb764))
* merge manifests ([48d1b5a](https://github.com/kainlite/gitops-operator/commit/48d1b5a577cc657c1e5406f8db19b337efcfe530))
* migrate to tempo ([3049194](https://github.com/kainlite/gitops-operator/commit/3049194c7690213203e10d1aeb945d56f6b01cf6))
* minor refactor ([72c67df](https://github.com/kainlite/gitops-operator/commit/72c67df8fdc5756e39ac2f7d0c065abd29814a83))
* missing permissions for dependabot ([a672183](https://github.com/kainlite/gitops-operator/commit/a6721838089d2babcca15b8b6a9cb15af026d16d))
* more debugging lines ([36b424c](https://github.com/kainlite/gitops-operator/commit/36b424c5c508a95205b1c32917a82b9f07ee41bb))
* more tags ([9088eb5](https://github.com/kainlite/gitops-operator/commit/9088eb53466da8eb914523317267fb09e44a15ab))
* move dependabot actor check to step level ([3823d2c](https://github.com/kainlite/gitops-operator/commit/3823d2c210889e364ecef940cc3b15bc74f19a22))
* move image checker logic to the right place ([a47a692](https://github.com/kainlite/gitops-operator/commit/a47a692fb929294609621766b8e42d3a369791bd))
* move serial_test to dev deps and add secret ([783439d](https://github.com/kainlite/gitops-operator/commit/783439d2f9ada1ec2e3bfc91f7869e8bd9fe310e))
* move the tests to their own workflow ([2fb8ba7](https://github.com/kainlite/gitops-operator/commit/2fb8ba7a71a95b6c000dd61e0c5b6faa5ed337d5))
* multi-arch is fun they said ([0299ba6](https://github.com/kainlite/gitops-operator/commit/0299ba6362960a5364d3bd30e3c95bdad0f32ca6))
* needs ([1462fc7](https://github.com/kainlite/gitops-operator/commit/1462fc771b799e5aaeaf207be773f159050f29c1))
* opentelemetry should be with tracing ([0cd6283](https://github.com/kainlite/gitops-operator/commit/0cd62832040c91cb0f64dbf9f913409d93f63e40))
* optional fields ([e9d4d72](https://github.com/kainlite/gitops-operator/commit/e9d4d72352838afe970c7d80748861759e3c3db8))
* order ([124a124](https://github.com/kainlite/gitops-operator/commit/124a1245854fa1b1eb6f2beff0ea5b6d8b2f63a2))
* patch after the image is ready ([376192d](https://github.com/kainlite/gitops-operator/commit/376192d8bcd0d7c7a7f8c7e162aa026d0db2e32e))
* pick the right commit and patch the file ([275585b](https://github.com/kainlite/gitops-operator/commit/275585b203e445df1aaff5a6f04511244ff0f06c))
* re-enable tags ([bbabc58](https://github.com/kainlite/gitops-operator/commit/bbabc58f2c387818c91bb4688dda5da1874b0753))
* readme ([737bb2b](https://github.com/kainlite/gitops-operator/commit/737bb2bb825d2126b684a224025d176c1e409b9d))
* readme and reference branch ([b51dac5](https://github.com/kainlite/gitops-operator/commit/b51dac5b166c16e2b3b02895dd21d2b62ba3f777))
* refactor get latest sha a bit ([fc2a81c](https://github.com/kainlite/gitops-operator/commit/fc2a81c51659b1fe82b0864de372ae063c54011a))
* remaining references ([26beca7](https://github.com/kainlite/gitops-operator/commit/26beca7d0c3ade1585fd631c7e173b1370cdf2c1))
* remove invalid workflows permission from dependabot workflow ([89f341d](https://github.com/kainlite/gitops-operator/commit/89f341dfc337d44a690e31ffa0ccbe2ff844aaa1))
* remove OTLP logs export unsupported by tempo ([f89e4c4](https://github.com/kainlite/gitops-operator/commit/f89e4c4f24d18f5c46762ef74bc00bfef9978c87))
* remove prefix ([386361d](https://github.com/kainlite/gitops-operator/commit/386361d52b2b6e1964c32f073919fea36dce62a7))
* remove tracing from the core group ([6291f7c](https://github.com/kainlite/gitops-operator/commit/6291f7cf2c89abe4ea92d0b1d7374cb5819a1312))
* rename var and update docs ([2c6a011](https://github.com/kainlite/gitops-operator/commit/2c6a011ba47edd5e5874b51848af0fbf03183741))
* rename workflow ([1f6ca47](https://github.com/kainlite/gitops-operator/commit/1f6ca47ccd056bd7a7d92357a172260127931211))
* return results instead of the parsed deployments ([90cd958](https://github.com/kainlite/gitops-operator/commit/90cd95867496673ef8f780fe2b6a42868e6ff276))
* rollback small change ([b74234e](https://github.com/kainlite/gitops-operator/commit/b74234e95e791f2b03d47dda3ccf4fb61f3c2548))
* skip field Store (deployments list) ([f829da2](https://github.com/kainlite/gitops-operator/commit/f829da220c7a9ffce1ace42fad49dd69f44038e3))
* some typos and updates in the readme ([b67b745](https://github.com/kainlite/gitops-operator/commit/b67b7451f5ff987d887aae174a7cfc70d85039c4))
* split things around ([9f164cb](https://github.com/kainlite/gitops-operator/commit/9f164cb03e79a140833f9587665632f8c7347e08))
* switch to rust:alpine for reliable multi-arch builds ([d6eb18f](https://github.com/kainlite/gitops-operator/commit/d6eb18f91ee0e5f6b513c308c99dae79dd09aed9))
* test ([661c4e0](https://github.com/kainlite/gitops-operator/commit/661c4e041740b53b9f24c3cbb238b590f9a6e51e))
* test ([48a7eed](https://github.com/kainlite/gitops-operator/commit/48a7eed3e7a64f238f21e2c059c3f83efb3dc44c))
* test workflow and readme ([722c692](https://github.com/kainlite/gitops-operator/commit/722c692f8e07af2b70ff21ac3664e3e9303a9222))
* testing tag ([da78e35](https://github.com/kainlite/gitops-operator/commit/da78e356fa9cfa0ee7fb1c7d91fda9300428a85d))
* tests ([44e946b](https://github.com/kainlite/gitops-operator/commit/44e946bcd906f1a88a9349429560a26d513f0079))
* tests ([8880c2d](https://github.com/kainlite/gitops-operator/commit/8880c2dd990d870894d26a7fff895327d9b89630))
* tests ([efcc2e0](https://github.com/kainlite/gitops-operator/commit/efcc2e03e5d09c4ccea654712667337c0d1b37f7))
* tests and use Option ([cf3fe22](https://github.com/kainlite/gitops-operator/commit/cf3fe2287262407e46c74a23161c2ee94c1580fc))
* tests Dockerfile and test itself ([5e07ef7](https://github.com/kainlite/gitops-operator/commit/5e07ef7f741e3208947a657cacb8ff2713623ef2))
* tracing-opentelemetry version ([a56dfb0](https://github.com/kainlite/gitops-operator/commit/a56dfb049b97d8398d6b657c07d6656730839f07))
* try it in ci ([b5c6e51](https://github.com/kainlite/gitops-operator/commit/b5c6e51f50102c99a24256874e8cba9ae0516ca8))
* try pushing the manifests ([8fc2baa](https://github.com/kainlite/gitops-operator/commit/8fc2baaa41a86a02fd2f62bbf211e56b20e3c4d4))
* typo ([10192c6](https://github.com/kainlite/gitops-operator/commit/10192c6df6ab560c314d7384373184d4d69912cc))
* typo and improve test ([fce17b5](https://github.com/kainlite/gitops-operator/commit/fce17b52bed6bfaca1326b56ed954fea59146ae8))
* typos ([2c089d4](https://github.com/kainlite/gitops-operator/commit/2c089d4fb8508f512496b33248003c3fadc59620))
* update coverage action ([7a3d892](https://github.com/kainlite/gitops-operator/commit/7a3d892ab8a2e65384c16781106de64d473f7275))
* update kube ([1b9b24b](https://github.com/kainlite/gitops-operator/commit/1b9b24bad089198904ec2ea3de740e810a8ad44d))
* update readme and fix some typos ([00e7316](https://github.com/kainlite/gitops-operator/commit/00e73165dfa6052d93f4edff879c15cb7bdf5bdb))
* update test workflow ([3af684e](https://github.com/kainlite/gitops-operator/commit/3af684e8e87a65e2dfe572fa590c6303cc94fb39))
* updating new sha and some utils ([dc11ce5](https://github.com/kainlite/gitops-operator/commit/dc11ce5f53073933f8f2d4caf492b8fc74213ce9))
* use /home/nonroot ([154afb2](https://github.com/kainlite/gitops-operator/commit/154afb2568aa1a093cbf250f05b5cee16f400d1a))
* use musl ([61cc02a](https://github.com/kainlite/gitops-operator/commit/61cc02a788a536a6298f4019ab984da552fe9266))
* use musl.cc mirror with fallback for cross-compilation toolchain ([fd70560](https://github.com/kainlite/gitops-operator/commit/fd70560e62d307d5a5e4754811e53c097e363339))
* use parent commit and stable toolchain ([838e958](https://github.com/kainlite/gitops-operator/commit/838e95840ffa0a2f5ef8da44df66ee194f2355a1))
* use static path for the key ([0732ef9](https://github.com/kainlite/gitops-operator/commit/0732ef959072c0069bab24025452298a7b90642f))
* use the matrix ([1b3ffa6](https://github.com/kainlite/gitops-operator/commit/1b3ffa657c281c5b474068b2044853e13fafc7b6))
* use the matrix ([2265f0b](https://github.com/kainlite/gitops-operator/commit/2265f0b547850c959ecd710ca50d53086bb1b19c))
* use v0.1.x temporarily until a release is available ([539d4ea](https://github.com/kainlite/gitops-operator/commit/539d4eaa30a53f6bf32d44353d1583e7fd759131))
* welp ([93c8975](https://github.com/kainlite/gitops-operator/commit/93c8975b28c46fa3f3ef7668add5a059633430c5))
* welp, missing id ([86fd459](https://github.com/kainlite/gitops-operator/commit/86fd459edd6cb23ec772ce3723b1910eaa6964a1))
* whoops ([623dc5f](https://github.com/kainlite/gitops-operator/commit/623dc5f96ee3987f899c76f5d94b01916afb75c9))
* whoops ([d8a6896](https://github.com/kainlite/gitops-operator/commit/d8a6896b612d2401bccb159eabf6efa1ffd27f7f))
* whoops add missing steps ([c0efefb](https://github.com/kainlite/gitops-operator/commit/c0efefbbe9bcc8033a73f77196272a22785aac18))
* whoops remove two remaning debug println! ([5b7a0fe](https://github.com/kainlite/gitops-operator/commit/5b7a0fe6f4bbb211ec9239f9dc6d1a06e6a61c40))
* whoops, forgot one secret ([cdea6a7](https://github.com/kainlite/gitops-operator/commit/cdea6a753ce3867ab4938088f538338d1e025d7d))


### Refactoring

* add trait-based dependency injection for testable deployments ([b0a9eb1](https://github.com/kainlite/gitops-operator/commit/b0a9eb1336ad217dfd7c4abb987f614e106153fb))
