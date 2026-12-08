import {test,expect} from '@playwright/test';

test('hover hints use the pixel font, preserve descriptions and stay inside narrow windows',async({page})=>{
 await page.goto('/?demo=1');await page.evaluate(()=>document.fonts.ready);
 await expect(page.locator('body [title],svg title')).toHaveCount(0);
 const sidebar=page.getByRole('button',{name:'Collapse sidebar',exact:true});
 await sidebar.hover();const hint=page.getByRole('tooltip');await expect(hint).toHaveText('Collapse sidebar');
 await expect(hint).toHaveCSS('font-family',/Silkscreen/);await expect(hint).toHaveCSS('border-radius','0px');
 const id=await hint.getAttribute('id');await expect(sidebar).toHaveAttribute('aria-describedby',id!);
 await page.keyboard.press('Escape');await expect(hint).toHaveCount(0);await expect(sidebar).not.toHaveAttribute('aria-describedby');
 await sidebar.click();await page.getByRole('button',{name:'Devices',exact:true}).hover();await expect(hint).toHaveText('Devices');
 const item=await page.getByRole('button',{name:'Devices',exact:true}).boundingBox(),tip=await hint.boundingBox();expect(tip!.x).toBeGreaterThanOrEqual(item!.x+item!.width);
 await page.mouse.move(900,500);await expect(hint).toHaveCount(0);
 await page.getByRole('button',{name:'Expand sidebar',exact:true}).click();
 for(const width of [1160,360]){
  await page.setViewportSize({width,height:900});const adapter=page.getByRole('combobox',{name:'Wi-Fi adapter',exact:true});
  await adapter.hover();await expect(hint).toContainText('Ralink USB');
  await expect(adapter).toHaveAttribute('aria-describedby',/overview-adapter-note/);
  const bounds=await hint.boundingBox();expect(bounds!.x).toBeGreaterThanOrEqual(7);expect(bounds!.x+bounds!.width).toBeLessThanOrEqual(width-7);
  await page.keyboard.press('Escape');await expect(adapter).toHaveAttribute('aria-describedby','overview-adapter-note');
 }
});

test('keyboard and dialog hints use the same styling and dismiss without stale overlays',async({page})=>{
 await page.goto('/?demo=1');const overview=page.getByRole('button',{name:'Overview',exact:true});await expect(overview).toBeVisible();await page.keyboard.press('Tab');await expect(overview).toBeFocused();
 const hint=page.getByRole('tooltip');await expect(hint).toHaveText('Overview');await page.keyboard.press('Escape');await expect(hint).toHaveCount(0);
 await page.getByRole('button',{name:'Connect',exact:true}).click();
 await page.getByRole('button',{name:'Copy password',exact:true}).hover();await expect(hint).toHaveText('Copy password');
 expect(await hint.evaluate(el=>!!el.closest('dialog[open]'))).toBe(true);await expect(hint).toHaveCSS('font-family',/Silkscreen/);
 await page.screenshot({path:'checks/tooltip-0413-dialog.png'});
 await page.keyboard.press('Escape');await expect(page.getByRole('dialog')).toHaveCount(0);await expect(hint).toHaveCount(0);
 await page.getByRole('button',{name:'Settings',exact:true}).click();await page.getByRole('tab',{name:'Appearance',exact:true}).click();
 await page.getByRole('combobox',{name:'Theme',exact:true}).selectOption('phosphor');
 await page.getByRole('button',{name:'Collapse sidebar',exact:true}).hover();await expect(hint).toHaveText('Collapse sidebar');
 await page.screenshot({path:'checks/tooltip-0413-phosphor.png'});
 await page.locator('main').evaluate(el=>el.dispatchEvent(new Event('scroll')));await expect(hint).toHaveCount(0);
 await page.goto('/?demo=1&panel=quick');await page.getByRole('button',{name:'Hide panel',exact:true}).hover();await expect(hint).toHaveText('Hide panel');
});
