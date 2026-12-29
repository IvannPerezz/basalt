// Writes latest.json, which tells the installed apps about a new version: `latest.mjs <folder> <tag>`.
import { existsSync, readdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

const TARGETS = [
  [/-setup\.exe$/, ['windows-x86_64']],
  [/\.AppImage$/, ['linux-x86_64']],
  [/\.deb$/, ['linux-x86_64-deb']],
  [/\.app\.tar\.gz$/, ['darwin-x86_64', 'darwin-aarch64']],
]

const [folder, tag] = process.argv.slice(2)
if (!folder || !/^v\d+\.\d+\.\d+/.test(tag ?? '')) throw new Error('usage: latest.mjs <folder> <tag>')
const { repository } = JSON.parse(readFileSync(new URL('../identity.json', import.meta.url), 'utf8'))

const platforms = {}
for (const file of readdirSync(folder)) {
  const signature = join(folder, `${file}.sig`)
  const targets = TARGETS.find(([ending]) => ending.test(file))?.[1]
  if (!targets || !existsSync(signature)) continue
  const url = `${repository}/releases/download/${tag}/${encodeURIComponent(file)}`
  for (const target of targets) platforms[target] = { url, signature: readFileSync(signature, 'utf8').trim() }
}
if (Object.keys(platforms).length) {
  const latest = { version: tag.slice(1), pub_date: new Date().toISOString(), platforms }
  writeFileSync(join(folder, 'latest.json'), JSON.stringify(latest, null, 2))
} else console.log('Nothing is signed, so the installed apps will not be told.')
