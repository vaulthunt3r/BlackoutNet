import {defineConfig} from '@playwright/test';
import fs from 'node:fs';
import path from 'node:path';
const browsers=JSON.parse(fs.readFileSync(new URL('./node_modules/playwright-core/browsers.json',import.meta.url),'utf8'));
const revision=browsers.browsers.find((b:{name:string})=>b.name==='chromium-headless-shell').revision;
const localBrowser=path.resolve(`.tools/playwright/chromium_headless_shell-${revision}/chrome-headless-shell-win64/chrome-headless-shell.exe`);
const executablePath=process.env.BLACKOUTNET_TEST_BROWSER||(fs.existsSync(localBrowser)?localBrowser:undefined);
export default defineConfig({testDir:'./tests',timeout:30000,workers:1,use:{baseURL:'http://127.0.0.1:1420',viewport:{width:1160,height:780},launchOptions:{executablePath}},webServer:{command:'npm run preview',timeout:20000,url:'http://127.0.0.1:1420',reuseExistingServer:false},reporter:'list'});
