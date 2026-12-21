# Bootstrap 5.3.9 (vendored)

- Files: `bootstrap.min.css` and `LICENSE` (MIT), unmodified from the npm package `bootstrap@5.3.9`, paths `package/dist/css/bootstrap.min.css` and `package/LICENSE`.
- Source tarball: <https://registry.npmjs.org/bootstrap/-/bootstrap-5.3.9.tgz>, npm integrity `sha512-20cU0rcfw8WdxtVbmfU+xT2EjvVTw9Ror/h1Qvd7DXCujRg8OO9mdBCsmTHdJFf3BuadmBNJtgIuUXsBqSkk/w==`, SHA-256 `06bdf78289c3c12ea99d40df84eedf6278c724c73eebf38f11f3a65b44ec8c94`.
- `bootstrap.min.css` SHA-256: `9caac977a0af0c2229abd397eee3345899c4020da2a1a0b711c1cc543fe3719d`.
- Upstream: <https://github.com/twbs/bootstrap/releases/tag/v5.3.9>, docs <https://getbootstrap.com/docs/5.3/>.
- Not vendored: the source map named in the last line of the CSS (browsers with dev tools open request it and get a 404), and the JavaScript bundle (the navbar uses a CSS-only toggle).

To update, download the new tarball, check its integrity with `npm view bootstrap@<version> dist.integrity`, copy the same two files into a new `bootstrap-<version>` folder, and change the path in `resources/views/layouts/app.blade.php`.
