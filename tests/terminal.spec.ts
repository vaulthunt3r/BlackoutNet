import {test,expect} from '@playwright/test';
test('color themes remain readable, fit the window and preserve network controls',async({page})=>{
 const errors:string[]=[];page.on('pageerror',e=>errors.push(e.message));
 await page.goto('/?demo=1');
 for(const theme of ['phosphor','amber','cyan']){
  await page.getByRole('button',{name:"Settings",exact:true}).click();
  await page.getByRole('tab',{name:"Appearance",exact:true}).click();
  const name=theme[0].toUpperCase()+theme.slice(1);
  await page.getByRole('button',{name:`Theme ${name}`,exact:true}).click();
  await expect(page.locator('html')).toHaveAttribute('data-skin','pixel');
  await expect(page.locator('html')).toHaveAttribute('data-palette',theme);
  await expect(page.getByRole('combobox',{name:"Theme"})).toHaveValue(theme);
  await expect(page.getByRole('button',{name:`Theme ${name}`,exact:true})).toHaveAttribute('aria-pressed','true');
  await page.getByRole('button',{name:"Overview",exact:true}).click();
  const connect=page.getByRole('button',{name:"Connect",exact:true});
  for(const hover of [false,true]){
   if(hover)await connect.hover();else await page.mouse.move(0,0);
   const contrast=await connect.evaluate(el=>{const css=getComputedStyle(el);const l=(v:string)=>{const rgb=v.match(/[\d.]+/g)!.slice(0,3).map(Number).map(n=>{const s=n/255;return s<=.04045?s/12.92:((s+.055)/1.055)**2.4});return .2126*rgb[0]+.7152*rgb[1]+.0722*rgb[2]};const a=l(css.color),b=l(css.backgroundColor);return(Math.max(a,b)+.05)/(Math.min(a,b)+.05)});
   expect(contrast).toBeGreaterThanOrEqual(4.5);
  }
  await connect.click();await expect(page.getByRole('dialog').locator('.qr svg')).toBeVisible();
  await expect(page.getByRole('dialog').locator('.qr svg')).toHaveCSS('background-color','rgb(255, 255, 255)');await page.keyboard.press('Escape');
  for(const width of [1160,760,360]){await page.setViewportSize({width,height:900});expect(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth+1)).toBe(true)}
  await page.setViewportSize({width:1160,height:900});
  await page.screenshot({path:`checks/react-042-${theme}.png`});
 }
 await page.getByRole('button',{name:"Stop network",exact:true}).click();await expect(page.getByRole('button',{name:"Start network",exact:true})).toBeEnabled();
 await page.getByRole('button',{name:"Settings",exact:true}).click();await page.getByRole('tab',{name:"Appearance",exact:true}).click();
 await page.getByRole('combobox',{name:"Theme"}).selectOption('light');await expect(page.locator('html')).toHaveAttribute('data-skin','pixel');await expect(page.locator('html')).toHaveAttribute('data-theme','light');
 expect(errors).toEqual([]);
});
test('running indicator pulses green in every palette and stops with the network or reduced motion',async({page})=>{
 await page.emulateMedia({reducedMotion:'no-preference'});await page.goto('/?demo=1');
 for(const theme of ['light','dark','phosphor','amber','cyan']){
  await page.getByRole('button',{name:'Settings',exact:true}).click();await page.getByRole('tab',{name:'Appearance',exact:true}).click();
  await page.getByRole('combobox',{name:'Theme',exact:true}).selectOption(theme);
  await expect(page.getByRole('switch',{name:/Terminal effects|Эффекты терминала/})).toHaveCount(0);
  await page.getByRole('button',{name:'Overview',exact:true}).click();
  const light=page.locator('.network-state .network-indicator');
  await expect(light).toHaveCSS('animation-name','network-live');
  await expect(page.locator('.network-indicator')).toHaveCount(1);
  await expect(page.locator('footer')).not.toContainText('Network running');
  if(['phosphor','amber','cyan'].includes(theme))await expect(light).toHaveCSS('border-radius','0px');
  await expect(light).toHaveCSS('background-color',theme==='light'?'rgb(25, 123, 66)':'rgb(107, 234, 152)');
 }
 await page.getByRole('button',{name:'Settings',exact:true}).click();await page.getByRole('tab',{name:'Appearance',exact:true}).click();
 await page.getByRole('switch',{name:/Reduce motion/}).check();await page.getByRole('button',{name:'Overview',exact:true}).click();
 await expect(page.locator('.network-state .network-indicator')).toHaveCSS('animation-name','none');
 await page.getByRole('button',{name:'Stop network',exact:true}).click();await expect(page.locator('.network-state .network-indicator')).not.toHaveClass(/\bon\b/);
 await expect(page.getByText('Network stopped',{exact:true})).toHaveCount(1);
 await page.getByRole('button',{name:'Devices',exact:true}).click();await expect(page.locator('footer')).toContainText('Network stopped');
 await page.getByRole('button',{name:'Overview',exact:true}).click();
 await expect(page.locator('.network-state .network-indicator')).toHaveCSS('animation-name','none');
});
test('branding is static, cursor decoration is removed and navigation collapses immediately',async({page})=>{
 await page.goto('/?demo=1');
 await expect(page.locator('.sidebar .brand')).toHaveCSS('cursor','default');
 await expect(page.locator('.sidebar a.brand,.sidebar button.brand')).toHaveCount(0);
 await expect(page.locator('[class*=spotlight-card]')).toHaveCount(0);
 await page.getByRole('button',{name:'Settings',exact:true}).click();await page.locator('.brand-mark').click();
 await expect(page.getByRole('tab',{name:'Network',exact:true})).toBeVisible();
 await page.getByRole('button',{name:'Collapse sidebar'}).click();await expect(page.locator('.sidebar')).toHaveCSS('width','64px');
 await page.getByRole('button',{name:'Expand sidebar'}).click();await expect(page.locator('.sidebar')).toHaveCSS('width','218px');
 await page.getByRole('tab',{name:'Appearance',exact:true}).click();await page.getByRole('combobox',{name:'Theme',exact:true}).selectOption('amber');
 expect(await page.locator('.workspace').evaluate(el=>getComputedStyle(el,'::after').content)).toBe('none');
 await expect(page.locator('html')).not.toHaveAttribute('data-effects');
 await page.setViewportSize({width:360,height:950});expect(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth+1)).toBe(true);
});
test('built-in English covers every settings category, connection dialog and quick panel',async({page})=>{
 await page.goto('/?demo=1');await expect(page.locator('html')).toHaveAttribute('lang','en');
 await page.getByRole('button',{name:'Settings',exact:true}).click();
 for(const name of ['Network','Automation','Notifications','Appearance','Window & startup']){
  await page.getByRole('tab',{name,exact:true}).click();expect(await page.locator('body').innerText()).not.toMatch(/[А-Яа-яЁё]/);
 }
 await page.getByRole('button',{name:'Overview',exact:true}).click();await page.getByRole('button',{name:'Connect',exact:true}).click();expect(await page.getByRole('dialog').innerText()).not.toMatch(/[А-Яа-яЁё]/);await page.keyboard.press('Escape');
 await page.goto('/?demo=1&panel=quick');expect(await page.locator('body').innerText()).not.toMatch(/[А-Яа-яЁё]/);
});
