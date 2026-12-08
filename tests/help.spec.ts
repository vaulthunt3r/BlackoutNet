import {test,expect,type Page} from '@playwright/test';

async function openHelp(page:Page){await page.getByRole('button',{name:'Help',exact:true}).click();await expect(page.getByRole('heading',{name:'Help',exact:true})).toBeVisible()}

test('Help stays accessible offline, sits beside Settings and supports keyboard topics',async({page,context})=>{
 await page.goto('/?demo=1');await page.evaluate(()=>document.fonts.ready);
 const settings=await page.getByRole('button',{name:'Settings',exact:true}).boundingBox(),help=await page.getByRole('button',{name:'Help',exact:true}).boundingBox();
 expect(help!.y).toBeGreaterThan(settings!.y);expect(help!.y-settings!.y-settings!.height).toBeLessThan(16);
 await context.setOffline(true);await page.keyboard.press('F1');
 await expect(page.getByRole('heading',{name:'Help',exact:true})).toBeFocused();
 await expect(page.getByRole('heading',{name:'Wi-Fi when there is no internet to share'})).toBeVisible();
 await expect(page.getByRole('tab',{name:'Start here'})).toHaveAttribute('aria-selected','true');
 await page.getByRole('tab',{name:'Start here'}).focus();await page.keyboard.press('ArrowRight');
 await expect(page.getByRole('tabpanel',{name:'Common questions'})).toBeVisible();
 const noInternet=page.locator('summary').filter({hasText:'My phone says No internet'});await noInternet.focus();await page.keyboard.press('Enter');
 await expect(page.getByText('This is expected:',{exact:false})).toBeVisible();
 await page.getByRole('tab',{name:'Common questions'}).focus();await page.keyboard.press('End');
 await expect(page.getByRole('tabpanel',{name:'About',exact:true})).toBeVisible();await expect(page.locator('.help-identity')).toContainText('BlackoutNet');
 await page.getByRole('button',{name:'Overview',exact:true}).click();await expect(page.locator('.network-state')).toContainText('Network running');await expect(page.locator('.device-total')).toHaveText('1');
});

test('F1 closes credential dialogs safely, preserves drafts and routes help links to the right settings',async({page})=>{
 await page.goto('/?demo=1');await page.getByRole('button',{name:'Connect',exact:true}).click();await page.getByRole('button',{name:'Show password',exact:true}).click();
 await page.keyboard.press('F1');await expect(page.getByRole('dialog')).toHaveCount(0);await expect(page.getByText('ExampleOnly26',{exact:true})).toHaveCount(0);
 await page.getByRole('button',{name:'Go to Overview',exact:true}).click();await expect(page.locator('.network-state')).toContainText('Network running');
 await page.getByRole('button',{name:'Stop network',exact:true}).click();await page.getByRole('button',{name:'Settings',exact:true}).click();
 await page.getByLabel('Network name',{exact:true}).fill('Unsaved local name');await page.getByRole('button',{name:'Generate password',exact:true}).click();const draft=await page.getByLabel('New password',{exact:true}).inputValue();
 await page.keyboard.press('F1');await page.getByRole('tab',{name:'Common questions',exact:true}).click();
 await page.locator('summary').filter({hasText:'Why can I not use my Wi-Fi adapter?'}).click();await page.locator('details[open]').getByRole('button',{name:'Open network settings'}).click();
 await expect(page.getByLabel('Network name',{exact:true})).toHaveValue('Unsaved local name');await expect(page.getByLabel('New password',{exact:true})).toHaveValue(draft);
 for(const [question,button,target] of [
  ['Can the network start when power','Open automation settings','Automation'],
  ['Why are there no notifications','Open notification settings','Notifications'],
  ['Does closing the window','Open window settings','Window & startup']
 ]){
  await openHelp(page);await page.getByRole('tab',{name:'Common questions',exact:true}).click();await page.locator('summary').filter({hasText:question}).click();await page.locator('details[open]').getByRole('button',{name:button,exact:true}).click();await expect(page.getByRole('tab',{name:target,exact:true})).toHaveAttribute('aria-selected','true');
 }
 await openHelp(page);await page.getByRole('tab',{name:'About',exact:true}).click();await page.locator('.help').getByRole('button',{name:'Events',exact:true}).click();await expect(page.getByRole('heading',{name:'Event log',exact:true})).toBeVisible();
});

test('Help follows the pixel themes and fits expanded, collapsed and narrow layouts',async({page})=>{
 await page.goto('/?demo=1');const errors:string[]=[];page.on('pageerror',e=>errors.push(e.message));
 for(const theme of ['hacker','game-boy','light']){
  await page.setViewportSize({width:1160,height:780});await page.getByRole('button',{name:'Settings',exact:true}).click();await page.getByRole('tab',{name:'Appearance',exact:true}).click();await page.getByRole('combobox',{name:'Theme',exact:true}).selectOption(theme);await openHelp(page);
  await expect(page.locator('html')).toHaveAttribute('data-palette',theme);await expect(page.locator('.help svg.lucide')).toHaveCount(0);
  for(const size of [{width:1160,height:780},{width:760,height:600},{width:360,height:900}]){
   await page.setViewportSize(size);
   for(const tab of ['Start here','Common questions','About']){
    await page.getByRole('tab',{name:tab,exact:true}).click();if(tab==='Common questions')for(const summary of await page.locator('.help summary').all())await summary.click();
    const overflow=await page.locator('main').evaluate(main=>({document:document.documentElement.scrollWidth>innerWidth+1,horizontal:main.scrollWidth>main.clientWidth+1,nested:[...main.querySelectorAll('*')].filter(el=>/(auto|scroll)/.test(getComputedStyle(el).overflowY)&&el.scrollHeight>el.clientHeight+1).length}));
    expect(overflow,`${theme}/${size.width}/${tab}`).toEqual({document:false,horizontal:false,nested:0});expect(await page.locator('.help').innerText()).not.toMatch(/[А-Яа-яЁё]/);
   }
  }
 }
 await page.setViewportSize({width:1160,height:780});await page.getByRole('button',{name:'Settings',exact:true}).click();await page.getByRole('tab',{name:'Appearance',exact:true}).click();await page.getByRole('combobox',{name:'Theme',exact:true}).selectOption('hacker');await openHelp(page);await page.screenshot({path:'checks/release-0415/help-start.png'});
 await page.getByRole('button',{name:'Collapse sidebar',exact:true}).click();await expect(page.locator('.sidebar')).toHaveCSS('width','64px');await page.getByRole('button',{name:'Overview',exact:true}).click();await openHelp(page);await page.getByRole('tab',{name:'Common questions',exact:true}).click();await page.locator('summary').first().click();await page.screenshot({path:'checks/release-0415/help-questions.png'});expect(errors).toEqual([]);
});

test('F1 in the quick panel opens the main Help page and help works without a network engine',async({page})=>{
 await page.goto('/?demo=1&panel=quick');await expect(page.getByRole('button',{name:'Stop network',exact:true})).toBeVisible();await page.keyboard.press('F1');await expect(page).toHaveURL(/demo=1&help=1/);await expect(page.getByRole('heading',{name:'Help',exact:true})).toBeVisible();await expect(page.locator('.quick')).toHaveCount(0);
 await page.goto('/?help=1');await expect(page.getByRole('heading',{name:'Help',exact:true})).toBeVisible();await expect(page.getByRole('heading',{name:'Connect in three steps',exact:true})).toBeVisible();
});
