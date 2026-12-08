import {test,expect,type Page} from '@playwright/test';
import {themes,themeId,resolveTheme} from '../ui/themes';

function luminance(hex:string){const rgb=hex.slice(1).match(/../g)!.map(v=>parseInt(v,16)/255).map(v=>v<=.04045?v/12.92:((v+.055)/1.055)**2.4);return .2126*rgb[0]+.7152*rgb[1]+.0722*rgb[2]}
function contrast(a:string,b:string){const x=luminance(a),y=luminance(b);return(Math.max(x,y)+.05)/(Math.min(x,y)+.05)}
async function appearance(page:Page){await page.goto('/?demo=1');await page.getByRole('button',{name:'Settings',exact:true}).click();await page.getByRole('tab',{name:'Appearance',exact:true}).click();await page.evaluate(()=>document.fonts.ready)}
async function overflow(page:Page){return page.evaluate(()=>{const main=document.querySelector('main')!;return {document:document.documentElement.scrollWidth>innerWidth+1,horizontal:main.scrollWidth>main.clientWidth+1,vertical:main.scrollHeight>main.clientHeight+1,nested:[...main.querySelectorAll('*')].filter(el=>{const s=getComputedStyle(el);return /(auto|scroll)/.test(s.overflowY)&&el.scrollHeight>el.clientHeight+1}).map(el=>el.className)}})}

test('the color catalog preserves older choices and has readable text and controls',()=>{
 expect(themes).toHaveLength(35);expect(new Set(themes.map(t=>t.id)).size).toBe(35);
 for(const t of themes){
  for(const bg of [t.bg,t.surface,t.sidebar])for(const fg of [t.text,t.muted,t.accent])expect(contrast(fg,bg),`${t.name}: ${fg} on ${bg}`).toBeGreaterThanOrEqual(4.5);
  const accentText=t.accent_text??(t.dark?t.bg:'#ffffff');
  expect(contrast(t.accent,accentText),`${t.name} accent control`).toBeGreaterThanOrEqual(4.5);
  expect(contrast(t.selection_bg??t.accent,t.selection_text??accentText),`${t.name} selected control`).toBeGreaterThanOrEqual(4.5);
  expect(themeId(t.id)).toBe(t.id);
 }
 for(const id of ['phosphor','amber','cyan'])expect(themeId('pixel',id)).toBe(id);
 expect(themeId('unknown')).toBe('system');expect(resolveTheme('system','phosphor',false).id).toBe('light');expect(resolveTheme('system','phosphor',true).id).toBe('dark');
});

test('one theme choice replaces palette and try-it and does not add scrollbars on desktop',async({page})=>{
 await page.setViewportSize({width:1160,height:780});await appearance(page);
 const select=page.getByRole('combobox',{name:'Theme',exact:true});
 await expect(select.locator('option')).toHaveCount(36);
 await expect(page.getByRole('combobox',{name:'Palette',exact:true})).toHaveCount(0);
 expect(await page.locator('.settings-content').innerText()).not.toMatch(/terminal|palette|try it/i);
 await expect(page.locator('.theme-choice')).toHaveCount(35);
 for(const t of themes){
  await page.getByRole('button',{name:`Theme ${t.name}`,exact:true}).click();
  await expect(select).toHaveValue(t.id);await expect(page.locator('html')).toHaveAttribute('data-skin','pixel');
  await expect(page.locator('html')).toHaveAttribute('data-palette',t.id);
  await expect(page.getByRole('button',{name:`Theme ${t.name}`,exact:true})).toHaveAttribute('aria-pressed','true');
  expect(await overflow(page),t.name).toEqual({document:false,horizontal:false,vertical:false,nested:[]});
 }
 for(const width of [1440,1024,760,360]){
  await page.setViewportSize({width,height:900});const o=await overflow(page);expect(o.document).toBe(false);expect(o.horizontal).toBe(false);expect(o.nested).toEqual([]);
 }
 await page.setViewportSize({width:1160,height:780});await select.selectOption('hacker');await page.screenshot({path:'checks/release-0414/themes-hacker.png'});
 await select.selectOption('game-boy');await page.screenshot({path:'checks/release-0414/themes-game-boy.png'});
});

test('all settings categories and themes keep horizontal scrolling out of the window',async({page})=>{
 await appearance(page);
 for(const width of [1160,760,360]){
  await page.setViewportSize({width,height:900});
  for(const theme of ['light','hacker','game-boy','blueprint']){
   await page.getByRole('tab',{name:'Appearance',exact:true}).click();await page.getByRole('combobox',{name:'Theme',exact:true}).selectOption(theme);
   for(const name of ['Network','Automation','Notifications','Appearance','Window & startup']){
    await page.getByRole('tab',{name,exact:true}).click();const o=await overflow(page);expect(o.document,`${width}/${theme}/${name}`).toBe(false);expect(o.horizontal,`${width}/${theme}/${name}`).toBe(false);expect(o.nested).toEqual([]);
   }
  }
 }
});

test('retro details and monochrome text apply throughout the window without leaking between themes',async({page})=>{
 await appearance(page);
 const choose=async(id:string)=>{await page.getByRole('button',{name:'Settings',exact:true}).click();await page.getByRole('tab',{name:'Appearance',exact:true}).click();await page.getByRole('combobox',{name:'Theme',exact:true}).selectOption(id);await expect(page.locator('html')).toHaveAttribute('data-palette',id)};
 const selectedNav=page.locator('.line-sidebar__button[aria-current=page]');
 await choose('dos');await expect(selectedNav).toHaveCSS('background-color','rgb(18, 52, 151)');await expect(selectedNav).toHaveCSS('color','rgb(255, 255, 255)');
 await choose('game-boy');await expect(selectedNav).toHaveCSS('background-color','rgb(22, 59, 22)');await expect(selectedNav).toHaveCSS('color','rgb(200, 228, 121)');
 await choose('blueprint');await expect(page.locator('main')).not.toHaveCSS('background-image','none');
 await page.getByRole('button',{name:'Overview',exact:true}).click();await page.screenshot({path:'checks/release-0414/overview-blueprint.png'});
 await choose('hacker');await expect(page.locator('main')).toHaveCSS('background-image','none');await expect(selectedNav).toHaveCSS('background-color','rgb(112, 255, 154)');
 await page.getByRole('button',{name:'Overview',exact:true}).click();await expect(page.locator('h1')).toHaveCSS('color','rgb(57, 255, 112)');await expect(page.locator('.network-indicator')).toHaveCSS('background-color','rgb(107, 234, 152)');
 await page.screenshot({path:'checks/release-0414/overview-hacker.png'});
 await choose('norton');await page.getByRole('button',{name:'Overview',exact:true}).click();await page.screenshot({path:'checks/release-0414/overview-norton.png'});
});

test('Follow Windows keeps pixel styling and theme colors reach Overview and the tray panel',async({page})=>{
 await page.emulateMedia({colorScheme:'light'});await appearance(page);
 await expect(page.locator('html')).toHaveAttribute('data-theme','light');
 await page.emulateMedia({colorScheme:'dark'});await expect(page.locator('html')).toHaveAttribute('data-theme','dark');await expect(page.locator('html')).toHaveAttribute('data-skin','pixel');
 for(const t of themes){
  await page.getByRole('tab',{name:'Appearance',exact:true}).click();await page.getByRole('combobox',{name:'Theme',exact:true}).selectOption(t.id);
  await page.getByRole('button',{name:'Overview',exact:true}).click();await expect(page.locator('.pixel-chart')).toBeVisible();await expect(page.locator('svg.lucide')).toHaveCount(0);await expect(page.locator('.network-indicator')).toHaveCSS('border-radius','0px');
  await expect(page.getByRole('heading',{name:'BlackoutNet',exact:true})).toBeVisible();await page.getByRole('button',{name:'Settings',exact:true}).click();
 }
 await page.goto('/?demo=1&panel=quick');await expect(page.locator('html')).toHaveAttribute('data-skin','pixel');await expect(page.locator('.pixel-icon').first()).toBeVisible();await expect(page.locator('svg.lucide')).toHaveCount(0);
});
