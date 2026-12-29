// Runs the Tauri CLI with the app identity from identity.json, so it is defined only once.
import { spawnSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import { createRequire } from 'node:module'

const { name, identifier } = JSON.parse(
  readFileSync(new URL('../identity.json', import.meta.url), 'utf8'),
)
const args = process.argv.slice(2)
if (['dev', 'build', 'bundle'].includes(args[0])) {
  // Must stay right after the subcommand: anything after `--` goes to cargo.
  args.splice(1, 0, '--config', JSON.stringify({ productName: name, identifier }))
}
const cli = createRequire(new URL('../apps/desktop/package.json', import.meta.url)).resolve(
  '@tauri-apps/cli/tauri.js',
)
const { status, error } = spawnSync(process.execPath, [cli, ...args], { stdio: 'inherit' })
if (error) throw error
process.exit(status ?? 1)
