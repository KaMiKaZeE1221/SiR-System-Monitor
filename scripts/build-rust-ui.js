'use strict';

const fs = require('fs');
const path = require('path');
const CleanCSS = require('clean-css');
const { minify: minifyHtml } = require('html-minifier-terser');
const terser = require('terser');

const root = path.resolve(__dirname, '..');
const output = path.join(root, 'rust-rewrite', 'ui');
const moduleFiles = [
  'networkUnits.js',
  'layoutPresets.js',
  'sensorOrder.js',
  'sensorAlerts.js',
  'sensorCatalogCache.js',
  'appTelemetry.js',
  'fanControl.js'
];

async function minifyJavaScript(source, filename) {
  const result = await terser.minify({ [filename]: source }, {
    compress: { passes: 2 },
    mangle: false,
    format: { comments: false }
  });
  if (!result.code) throw new Error(`Terser produced no output for ${filename}.`);
  return `${result.code}\n`;
}

async function main() {
  fs.mkdirSync(output, { recursive: true });

  let html = fs.readFileSync(path.join(root, 'index.html'), 'utf8');
  html = html.replace(
    '<script src="app.js"></script>',
    '<script src="rust-bridge.js"></script>\n  <script src="compat-modules.js"></script>\n  <script src="app.js"></script>'
  );
  html = await minifyHtml(html, {
    collapseWhitespace: true,
    conservativeCollapse: true,
    removeComments: true,
    removeRedundantAttributes: true,
    sortAttributes: true,
    sortClassName: false
  });
  fs.writeFileSync(path.join(output, 'index.html'), `${html}\n`);

  let css = fs.readFileSync(path.join(root, 'styles.css'), 'utf8');
  css += `

.rust-migration-badge {
  position: fixed;
  right: 12px;
  bottom: 10px;
  z-index: 100000;
  padding: 4px 8px;
  border: 1px solid color-mix(in srgb, var(--accent, #f97316) 75%, transparent);
  border-radius: 999px;
  background: color-mix(in srgb, var(--background, #171717) 88%, transparent);
  color: var(--accent, #f97316);
  font: 700 10px/1.2 system-ui, sans-serif;
  letter-spacing: .08em;
  pointer-events: none;
  opacity: .78;
}
`;
  const minifiedCss = new CleanCSS({ level: 2 }).minify(css);
  if (minifiedCss.errors.length) throw new Error(minifiedCss.errors.join('\n'));
  fs.writeFileSync(path.join(output, 'styles.css'), `${minifiedCss.styles}\n`);
  const appSource = fs.readFileSync(path.join(root, 'app.js'), 'utf8');
  fs.writeFileSync(
    path.join(output, 'app.js'),
    await minifyJavaScript(appSource, 'app.js')
  );

  let overlayHtml = fs.readFileSync(path.join(root, 'overlay.html'), 'utf8');
  overlayHtml = overlayHtml.replace(
    '<script src="overlay.js"></script>',
    '<script src="rust-bridge.js"></script>\n  <script src="overlay.js"></script>'
  );
  overlayHtml = await minifyHtml(overlayHtml, {
    collapseWhitespace: true,
    conservativeCollapse: true,
    removeComments: true,
    removeRedundantAttributes: true
  });
  fs.writeFileSync(path.join(output, 'overlay-rust.html'), `${overlayHtml}\n`);
  const overlaySource = fs.readFileSync(path.join(root, 'overlay.js'), 'utf8');
  fs.writeFileSync(
    path.join(output, 'overlay.js'),
    await minifyJavaScript(overlaySource, 'overlay.js')
  );

  for (const asset of ['SiR_SM_Circle.ico', 'SiR_SM_Source_sq.png']) {
    const source = path.join(root, asset);
    if (fs.existsSync(source)) fs.copyFileSync(source, path.join(output, asset));
  }

  const bundle = moduleFiles.map((file) => {
    const id = `./${path.basename(file, '.js')}`;
    const source = fs.readFileSync(path.join(root, file), 'utf8');
    return `window.__sirRegisterModule(${JSON.stringify(id)}, function(module, exports, require) {\n${source}\n});`;
  }).join('\n\n');
  fs.writeFileSync(
    path.join(output, 'compat-modules.js'),
    await minifyJavaScript(`'use strict';\n\n${bundle}\n`, 'compat-modules.js')
  );

  console.log(`Generated minified Rust compatibility UI from ${moduleFiles.length} shared modules.`);
}

main().catch((error) => {
  console.error(error && error.stack ? error.stack : error);
  process.exitCode = 1;
});
