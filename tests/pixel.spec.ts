import {test,expect} from '@playwright/test';
import {pixelBuckets} from '../ui/components/PixelTraffic';
import {eventMarker} from '../ui/components/EventLog';
async function pixel(page:import('@playwright/test').Page){
 await page.goto('/?demo=1');await page.getByRole('button',{name:'Settings',exact:true}).click();await page.getByRole('tab',{name:'Appearance',exact:true}).click();await page.getByRole('combobox',{name:'Theme',exact:true}).selectOption('phosphor');await expect(page.locator('html')).toHaveAttribute('data-skin','pixel');await page.evaluate(()=>document.fonts.ready);
}
test('traffic buckets preserve rates and gaps; event markers distinguish disconnection',()=>{
 const result=pixelBuckets([{time:0,rx:20,tx:40},{time:10,rx:40,tx:20},{time:60,rx:0,tx:0}],60,3);
 expect(result.map(b=>[b.rx,b.tx,b.n])).toEqual([[30,30,2],[0,0,0],[0,0,1]]);
 expect(eventMarker('Device disconnected').tag).toBe('[-]');expect(eventMarker('Could not start network').tag).toBe('[!]');expect(eventMarker('Device connected').tag).toBe('[+]');
 expect(eventMarker('Wi-Fi Direct started. The network runs until stopped or the app exits.').tag).toBe('[OK]');
});
test('Color themes, local font and full icon set switch without changing network settings',async({page})=>{
 const errors:string[]=[];page.on('pageerror',e=>errors.push(e.message));await pixel(page);
 expect(await page.evaluate(()=>document.fonts.check('16px Silkscreen'))).toBe(true);
 for(const palette of ['phosphor','amber','cyan']){
  await page.getByRole('combobox',{name:'Theme',exact:true}).selectOption(palette);await expect(page.locator('html')).toHaveAttribute('data-palette',palette);
  await page.getByRole('button',{name:'Overview',exact:true}).click();await expect(page.locator('.pixel-icon').first()).toBeVisible();await expect(page.locator('svg.lucide')).toHaveCount(0);await expect(page.locator('.network-indicator')).toHaveCount(1);await expect(page.locator('.network-indicator')).toHaveCSS('border-radius','0px');await expect(page.locator('.network-indicator')).toHaveCSS('background-color','rgb(107, 234, 152)');
  await expect(page.getByRole('heading',{name:'BlackoutNet',exact:true})).toBeVisible();
  await page.setViewportSize({width:1440,height:960});await page.screenshot({path:`checks/pixel-043-${palette}.png`});
  await page.getByRole('button',{name:'Settings',exact:true}).click();await page.getByRole('tab',{name:'Appearance',exact:true}).click();
 }
 await page.getByRole('combobox',{name:'Theme',exact:true}).selectOption('dark');await expect(page.locator('html')).toHaveAttribute('data-skin','pixel');await expect(page.locator('.pixel-icon').first()).toBeVisible();
 await page.getByRole('combobox',{name:'Theme',exact:true}).selectOption('cyan');await expect(page.getByRole('combobox',{name:'Theme',exact:true})).toHaveValue('cyan');expect(errors).toEqual([]);
});
test('block graph supports independent series, keyboard inspection and real empty state',async({page})=>{
 await pixel(page);await page.getByRole('button',{name:'Overview',exact:true}).click();
 await expect(page.locator('.pixel-rx')).toHaveAttribute('d',/^M/);await expect(page.locator('.pixel-tx')).toHaveAttribute('d',/^M/);
 await page.getByRole('checkbox',{name:/RX/}).uncheck();await expect(page.locator('.pixel-rx')).toHaveCount(0);await expect(page.locator('.pixel-tx')).toBeVisible();
 await page.getByRole('checkbox',{name:/TX/}).uncheck();await expect(page.locator('.pixel-chart-readout')).toHaveText('Both series are hidden.');
 await page.getByRole('checkbox',{name:/RX/}).check();await page.getByRole('checkbox',{name:/TX/}).check();await page.locator('.pixel-chart').focus();await page.keyboard.press('ArrowLeft');await expect(page.locator('.pixel-chart-readout')).toContainText('ago');await page.keyboard.press('Escape');await expect(page.locator('.pixel-chart-readout')).toContainText('Hover');
 await page.getByRole('button',{name:'Stop network',exact:true}).click();await expect(page.getByText('Network stopped',{exact:true})).toHaveCount(1);await expect(page.locator('.network-indicator')).toHaveCSS('animation-name','none');
});
test('pixel settings, devices, QR and sidebar remain usable at desktop and narrow widths',async({page})=>{
 await pixel(page);
 for(const name of ['Network','Automation','Notifications','Appearance','Window & startup']){await page.getByRole('tab',{name,exact:true}).click();await expect(page.locator('svg.lucide')).toHaveCount(0);expect(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth+1)).toBe(true)}
 await page.getByRole('tab',{name:'Notifications',exact:true}).click();await expect(page.locator('.switch').first()).toHaveCSS('border-radius','0px');await page.getByRole('switch',{name:'Notification sound',exact:false}).check();await expect(page.getByRole('switch',{name:'Notification sound',exact:false})).toBeChecked();
 await page.getByRole('button',{name:'Overview',exact:true}).click();await page.locator('.pixel-device-row').click();await page.getByLabel('Name',{exact:true}).fill('Мой телефон');await page.getByRole('button',{name:'Save',exact:true}).click();await expect(page.locator('.pixel-device-name')).toContainText('Мой телефон');
 await page.getByRole('button',{name:'Connect',exact:true}).click();await expect(page.getByRole('dialog').locator('.qr svg')).toBeVisible();await expect(page.getByRole('dialog').locator('.qr svg')).toHaveCSS('background-color','rgb(255, 255, 255)');await page.screenshot({path:'checks/pixel-043-qr.png'});await page.keyboard.press('Escape');
 await page.getByRole('button',{name:'Collapse sidebar',exact:true}).click();await expect(page.locator('.sidebar')).toHaveCSS('width','64px');await page.getByRole('button',{name:'Expand sidebar',exact:true}).click();
 for(const width of [1440,1160,760,360]){await page.setViewportSize({width,height:900});expect(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth+1)).toBe(true);await page.screenshot({path:`checks/pixel-043-width-${width}.png`})}
});
