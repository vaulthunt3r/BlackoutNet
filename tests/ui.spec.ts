import {test,expect} from '@playwright/test';
test('Direct mode uses the shared network controls and reports GO capabilities honestly',async({page})=>{
 await page.goto('/?demo=1');await page.getByRole('button',{name:"Stop network",exact:true}).click();
 await page.getByRole('button',{name:"Settings",exact:true}).click();
 const choice=page.getByRole('combobox',{name:"Wi-Fi adapter",exact:true});
 await choice.selectOption('demo-intel');await expect(page.getByLabel("Connection method",{exact:true})).toHaveCount(0);
 await expect(choice).toHaveValue('demo-intel');
 await page.getByText("Access point capabilities",{exact:true}).click();
 await expect(page.getByText("WPA3 access point",{exact:true}).locator('..')).toContainText("Not supported");
 await expect(page.getByText("5 GHz access point",{exact:true}).locator('..')).toContainText("Supported");
 await page.getByRole('button',{name:"Save network settings"}).click();
 await page.getByRole('button',{name:"Overview",exact:true}).click();await page.getByRole('button',{name:"Start network",exact:true}).click();
 await page.getByRole('button',{name:"Connect",exact:true}).click();await expect(page.getByRole('dialog')).toBeVisible();await page.keyboard.press('Escape');
 await page.getByRole('button',{name:"Settings",exact:true}).click();await expect(choice).toHaveValue('demo-intel');await expect(choice).toBeDisabled();
 await page.getByRole('button',{name:"Overview",exact:true}).click();await page.getByRole('button',{name:"Stop network",exact:true}).click();
 await page.getByRole('button',{name:"Settings",exact:true}).click();await choice.selectOption('demo-usb');await expect(page.locator('.adapter-hardware-name')).toContainText('Ralink USB');
});
test('device metric visibly follows the device list with animation enabled',async({page})=>{
 await page.emulateMedia({reducedMotion:'no-preference'});
 await page.goto('/?demo=1');
 await expect(page.locator('.app')).not.toHaveClass(/reduce-motion/);
 await expect(page.locator('.nav-count')).toHaveText('1');
 // Pixel themes use a painted static numeral, even with animations enabled.
 await expect(page.locator('.device-total')).toBeVisible();
 await expect(page.locator('.device-total')).toHaveText('1');
 await expect(page.locator('.device-total .counter')).toHaveCount(0);
 await page.getByRole('button',{name:"Stop network",exact:true}).click();
 await expect(page.locator('.nav-count')).toHaveText('0');
 await expect(page.locator('.device-total')).toHaveText('0');
 await page.emulateMedia({reducedMotion:'reduce'});await page.reload();
 await expect(page.locator('.device-total')).toHaveText('1');
 await expect(page.locator('.device-total .counter')).toHaveCount(0);
});
test('overview, devices and connection dialog expose real controls',async({page})=>{
 await page.goto('/?demo=1');await expect(page.getByText("Demo data · actions do not change Windows")).toBeVisible();
 await expect(page.getByRole('button',{name:"Connect",exact:true})).toHaveCount(1);await expect(page.getByText('Connection details',{exact:true})).toHaveCount(0);
 await expect(page.getByRole('button',{name:'Quick actions',exact:true})).toHaveCount(0);await expect(page.getByRole('button',{name:'Minimize to tray',exact:true})).toHaveCount(0);await expect(page.getByText('Local mode',{exact:true})).toHaveCount(0);
 await page.getByRole('button',{name:"Connect",exact:true}).click();await expect(page.getByRole('dialog')).toBeVisible();await expect(page.getByRole('dialog').locator('svg').filter({has:page.locator('path')}).first()).toBeVisible();
 await page.getByRole('button',{name:"Show password"}).click();await expect(page.getByText('ExampleOnly26')).toBeVisible();await page.keyboard.press('Escape');await expect(page.getByRole('dialog')).not.toBeVisible();
 await page.getByRole('button',{name:"Devices",exact:true}).click();await expect(page.getByRole('heading',{name:"Devices",exact:true})).toBeVisible();await expect(page.getByText('192.168.137.89')).toBeVisible();
});
test('settings prevent editing a live network, then save after stopping',async({page})=>{
 await page.goto('/?demo=1');await page.getByRole('button',{name:"Settings",exact:true}).click();await expect(page.getByLabel("Network name")).toBeDisabled();
 await page.getByRole('button',{name:"Overview",exact:true}).click();await page.getByRole('button',{name:"Stop network",exact:true}).click();await page.getByRole('button',{name:"Settings",exact:true}).click();
 await expect(page.getByLabel("Network name")).toBeEnabled();await page.getByLabel("Network name").fill('Blackout Home');await page.getByRole('button',{name:"Save network settings"}).click();await expect(page.locator('.toast[role="status"]')).toHaveText("Network settings saved");
 await page.getByRole('button',{name:"Overview",exact:true}).click();await expect(page.locator('.network-name')).toHaveText('Blackout Home.');
});
test('automation has independent three-way rules and no confusing hour pause',async({page})=>{
 await page.goto('/?demo=1');await page.getByRole('button',{name:"Settings",exact:true}).click();await page.getByRole('tab',{name:"Automation",exact:true}).focus();await page.keyboard.press('Enter');
 const offline=page.getByRole('combobox',{name:"When internet is lost",exact:true}),battery=page.getByRole('combobox',{name:"When switching to battery",exact:true});
 await expect(offline).toHaveValue('ask');await expect(battery).toHaveValue('off');
 await battery.selectOption('auto');await expect(battery).toHaveValue('auto');await expect(offline).toHaveValue('ask');
 await offline.selectOption('off');await expect(offline).toHaveValue('off');await expect(battery).toHaveValue('auto');
 await battery.selectOption('ask');await expect(battery).toHaveValue('ask');
 await expect(page.getByRole('button',{name:'Pause suggestions for an hour'})).toHaveCount(0);
 for(const width of [1160,760,360]){await page.setViewportSize({width,height:950});expect(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth+1)).toBe(true);}
 await page.getByRole('button',{name:"notification settings"}).click();await expect(page.getByRole('tab',{name:"Notifications"})).toHaveAttribute('aria-selected','true');
 await page.getByRole('tab',{name:"Automation"}).click();await expect(battery).toHaveValue('ask');await expect(offline).toHaveValue('off');
 await page.setViewportSize({width:1160,height:950});await page.screenshot({path:'checks/react-automation.png',fullPage:true});
});

test('notification choices survive disabling the master switch and remain separate from startup suggestions',async({page})=>{
 await page.goto('/?demo=1');await page.getByRole('button',{name:"Settings",exact:true}).click();await page.getByRole('tab',{name:"Notifications",exact:true}).click();
 const master=page.getByRole('switch',{name:"Show notifications",exact:true}),connected=page.getByRole('switch',{name:/^Device connected/}),disconnected=page.getByRole('switch',{name:"Device disconnected",exact:true}),sound=page.getByRole('switch',{name:/^Notification sound/});
 const started=page.getByRole('switch',{name:/^Network started/}),stopped=page.getByRole('switch',{name:/^Network stopped/});
 await expect(started).toBeChecked();await expect(stopped).toBeChecked();await started.uncheck();
 await expect(master).toBeChecked();await expect(sound).not.toBeChecked();await disconnected.uncheck();await sound.check();await master.uncheck();
 await expect(connected).toBeChecked();await expect(connected).toBeDisabled();await expect(sound).toBeChecked();await expect(page.getByRole('button',{name:"Test notification"})).toBeDisabled();
 await expect(started).not.toBeChecked();await expect(started).toBeDisabled();await expect(stopped).toBeChecked();await expect(stopped).toBeDisabled();
 await master.check();await expect(disconnected).not.toBeChecked();await expect(sound).toBeChecked();await page.getByRole('button',{name:"Test notification"}).click();await expect(page.getByRole('status')).toContainText("Demo: no Windows notification was sent");
 await page.getByRole('tab',{name:"Automation",exact:true}).click();await expect(page.getByRole('combobox',{name:"When internet is lost",exact:true})).toHaveValue('ask');await expect(master).toHaveCount(0);
 await page.getByRole('tab',{name:"Notifications",exact:true}).click();await expect(disconnected).not.toBeChecked();
 await expect(started).not.toBeChecked();await expect(stopped).toBeChecked();await started.check();await stopped.uncheck();await expect(started).toBeChecked();await expect(stopped).not.toBeChecked();
 for(const width of [1160,760,360]){await page.setViewportSize({width,height:950});expect(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth+1)).toBe(true);}
 await page.setViewportSize({width:1160,height:950});await page.screenshot({path:'checks/react-notifications.png',fullPage:true});
});
test('browser without explicit demo never pretends to manage Windows',async({page})=>{
 await page.goto('/');await expect(page.getByRole('alert')).toContainText('Open BlackoutNet.exe');await expect(page.getByRole('button',{name:"Start network"})).toBeDisabled();await expect(page.getByText('192.168.137.89')).toHaveCount(0);
});
test('quick tray panel stops and starts without a full window',async({page})=>{
 await page.goto('/?demo=1&panel=quick');await page.setViewportSize({width:390,height:600});await page.getByRole('button',{name:"Stop network",exact:true}).click();await expect(page.getByText("Network stopped")).toBeVisible();await page.getByRole('button',{name:"Start network"}).click();await expect(page.getByText("Network running")).toBeVisible();await page.screenshot({path:'checks/react-tray.png',fullPage:true});
});
test('start action stays readable on hover and minimize mode is selectable',async({page})=>{
 await page.goto('/?demo=1');await page.getByRole('button',{name:"Stop network",exact:true}).click();
 for(const theme of ['light','dark']){
  await page.getByRole('button',{name:"Settings",exact:true}).click();await page.getByRole('tab',{name:"Appearance",exact:true}).click();await page.getByLabel("Theme",{exact:true}).selectOption(theme);await expect(page.locator('html')).toHaveAttribute('data-theme',theme);
  await page.getByRole('tab',{name:"Window & startup",exact:true}).click();const mode=page.getByLabel("When minimizing",{exact:true});await mode.selectOption('tray');await expect(mode).toHaveValue('tray');await mode.selectOption('taskbar');await expect(mode).toHaveValue('taskbar');
  await page.getByRole('button',{name:"Overview",exact:true}).click();const start=page.getByRole('button',{name:"Start network",exact:true});await start.hover();
  const contrast=await start.evaluate(el=>{const css=getComputedStyle(el);const luminance=(value:string)=>{const rgb=value.match(/[\d.]+/g)!.slice(0,3).map(Number).map(n=>{const s=n/255;return s<=.04045?s/12.92:((s+.055)/1.055)**2.4});return .2126*rgb[0]+.7152*rgb[1]+.0722*rgb[2]};const a=luminance(css.color),b=luminance(css.backgroundColor);return (Math.max(a,b)+.05)/(Math.min(a,b)+.05)});expect(contrast).toBeGreaterThanOrEqual(4.5);
 }
});
test('layouts fit narrow screens and dark theme',async({page})=>{
 const errors:string[]=[];page.on('pageerror',e=>errors.push(e.message));await page.goto('/?demo=1');
 await page.screenshot({path:'checks/react-overview-light.png',fullPage:true});await page.getByRole('button',{name:"Settings",exact:true}).click();await page.getByRole('tab',{name:"Appearance",exact:true}).click();await page.getByLabel("Theme",{exact:true}).selectOption('dark');await expect(page.locator('html')).toHaveAttribute('data-theme','dark');await page.getByRole('button',{name:"Overview",exact:true}).click();await page.screenshot({path:'checks/react-overview-dark.png',fullPage:true});
 for(const width of [760,520,360]){await page.setViewportSize({width,height:1000});expect(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth+1)).toBeTruthy();}
 await page.screenshot({path:'checks/react-overview-narrow.png',fullPage:true});expect(errors).toEqual([]);
});
test('password generation remains a draft until saving the network form',async({page})=>{
 await page.goto('/?demo=1');await page.getByRole('button',{name:"Settings",exact:true}).click();
 await expect(page.getByRole('button',{name:"Generate password",exact:true})).toBeDisabled();
 await page.getByRole('tab',{name:"Appearance",exact:true}).click();await expect(page.getByText("Changes are saved immediately.")).toBeVisible();await page.getByRole('tab',{name:"Network",exact:true}).click();
 await page.getByRole('button',{name:"Overview",exact:true}).click();await page.getByRole('button',{name:"Stop network",exact:true}).click();await page.getByRole('button',{name:"Settings",exact:true}).click();
 const form=page.getByRole('form',{name:"Wi-Fi network settings"}),field=page.getByLabel("New password",{exact:true});
 await expect(form.getByRole('button',{name:"Save network settings"})).toBeVisible();
 await form.getByRole('button',{name:"Generate password",exact:true}).click();
 const first=await field.inputValue();expect(first).toMatch(/^[A-Za-z0-9_-]{20}$/);
 await form.getByRole('button',{name:"Generate password",exact:true}).click();
 const generated=await field.inputValue();expect(generated).toMatch(/^[A-Za-z0-9_-]{20}$/);expect(generated).not.toBe(first);
 await expect(field).toHaveAttribute('type','text');await page.getByRole('button',{name:"Hide new password"}).click();await expect(field).toHaveAttribute('type','password');
 await expect(page.getByText("Network settings saved",{exact:true})).toHaveCount(0);
 for(const width of [1160,760,360]){await page.setViewportSize({width,height:950});expect(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth+1)).toBe(true);}
 await page.setViewportSize({width:1160,height:950});
 const nameBox=await page.getByLabel("Network name").boundingBox(),passwordBox=await field.boundingBox();expect(Math.abs(nameBox!.height-passwordBox!.height)).toBeLessThan(1);
 await page.getByRole('button',{name:"Overview",exact:true}).click();await page.getByRole('button',{name:"Start network",exact:true}).click();await page.getByRole('button',{name:"Connect",exact:true}).click();await page.getByRole('button',{name:"Show password",exact:true}).click();await expect(page.getByRole('dialog').locator('code')).toHaveText('ExampleOnly26');await page.keyboard.press('Escape');
 await page.getByRole('button',{name:"Stop network",exact:true}).click();await page.getByRole('button',{name:"Settings",exact:true}).click();await expect(field).toHaveValue(generated);
 await form.getByRole('button',{name:"Save network settings"}).click();
 const saved=page.getByLabel("Network password",{exact:true});await expect(field).toHaveCount(0);await expect(saved).toHaveValue('••••••••••••');await expect(saved).toHaveAttribute('readonly','');
 await expect(page.getByText("Password saved. You can reveal it or set a new one.")).toBeVisible();
 await page.getByRole('button',{name:"Show saved password"}).click();await expect(saved).toHaveValue(generated);
 await page.getByRole('tab',{name:"Appearance"}).click();await page.getByRole('tab',{name:"Network",exact:true}).click();await expect(saved).toHaveAttribute('type','password');await expect(saved).toHaveValue('••••••••••••');
 await page.getByRole('button',{name:"Change password"}).click();await field.fill('CancelledPassword');await page.getByRole('button',{name:"Cancel change"}).click();await expect(saved).toHaveValue('••••••••••••');
 await page.getByRole('button',{name:"Overview",exact:true}).click();await page.getByRole('button',{name:"Start network",exact:true}).click();await page.getByRole('button',{name:"Connect",exact:true}).click();await page.getByRole('button',{name:"Show password",exact:true}).click();await expect(page.getByRole('dialog').locator('code')).toHaveText(generated);
});
test('adapter naming uses the hardware model or a custom name within network settings',async({page})=>{
 await page.goto('/?demo=1');await expect(page.locator('.adapter-label')).toContainText("Ralink USB · demo");
 await page.getByRole('button',{name:"Settings",exact:true}).click();await expect(page.getByRole('combobox',{name:"Wi-Fi adapter",exact:true})).toBeDisabled();await expect(page.getByRole('tab',{name:'Adapters',exact:true})).toHaveCount(0);await page.getByRole('button',{name:'Rename Ralink USB · demo',exact:true}).click();
 const naming=page.getByLabel("Display name",{exact:true});await expect(naming).toHaveValue('hardware');await naming.selectOption('custom');
 await page.getByRole('textbox',{name:"Custom name",exact:true}).fill('Мой USB Ralink');await page.getByRole('button',{name:"Save name",exact:true}).click();
 await expect(page.locator('.adapter-label')).toContainText('Мой USB Ralink');await expect(page.locator('.adapter-hardware-name')).toContainText('Мой USB Ralink');
 await page.getByRole('button',{name:"Overview",exact:true}).click();await expect(page.locator('.network-state')).toContainText("Network running");
 await page.getByRole('button',{name:"Settings",exact:true}).click();await page.getByRole('button',{name:'Rename Мой USB Ralink',exact:true}).click();await expect(naming).toHaveValue('custom');await expect(page.getByRole('textbox',{name:"Custom name",exact:true})).toHaveValue('Мой USB Ralink');
 await naming.selectOption('hardware');await page.getByRole('button',{name:"Save name",exact:true}).click();await expect(page.locator('.adapter-label')).toContainText("Ralink USB · demo");
 await page.screenshot({path:'checks/react-network-settings.png',fullPage:true});
});

test('settings categories isolate controls and collapsed navigation remains usable',async({page})=>{
 await page.goto('/?demo=1');await page.getByRole('button',{name:"Collapse sidebar",exact:true}).click();await expect(page.locator('.sidebar')).toHaveCSS('width','64px');await expect(page.getByRole('button',{name:"Expand sidebar",exact:true})).toHaveAttribute('aria-expanded','false');
 await page.getByRole('button',{name:"Settings",exact:true}).click();await expect(page.getByRole('tab',{name:"Network",exact:true})).toHaveAttribute('aria-selected','true');await expect(page.getByLabel("Network name")).toBeVisible();await expect(page.getByLabel("Theme",{exact:true})).toHaveCount(0);await expect(page.getByRole('tab')).toHaveCount(6);for(const tab of await page.getByRole('tab').all())await expect(tab.locator('svg')).toBeVisible();
 await page.getByRole('tab',{name:"Network",exact:true}).focus();await page.keyboard.press('ArrowRight');await expect(page.getByRole('tabpanel',{name:"Automation",exact:true})).toBeVisible();await expect(page.getByLabel("Network name")).toHaveCount(0);
 await page.keyboard.press('ArrowRight');await expect(page.getByRole('tabpanel',{name:"Notifications",exact:true})).toBeVisible();await page.keyboard.press('ArrowRight');await expect(page.getByLabel("Theme",{exact:true})).toBeVisible();await expect(page.getByLabel("When minimizing",{exact:true})).toHaveCount(0);
 await page.keyboard.press('End');await expect(page.getByRole('tabpanel',{name:'Keyboard shortcuts',exact:true})).toBeVisible();await page.keyboard.press('ArrowLeft');await expect(page.getByLabel("When minimizing",{exact:true})).toBeVisible();await expect(page.getByLabel("Theme",{exact:true})).toHaveCount(0);
 await page.getByRole('button',{name:"Overview",exact:true}).click();await expect(page.locator('.network-state')).toContainText("Network running");await page.screenshot({path:'checks/react-collapsed.png',fullPage:true});
 await page.getByRole('button',{name:"Expand sidebar",exact:true}).click();await expect(page.locator('.sidebar')).toHaveCSS('width','218px');
});
