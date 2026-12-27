import os; H=os.path.dirname(os.path.abspath(__file__))+'/'; os.makedirs('/tmp/mob',exist_ok=True)
from playwright.sync_api import sync_playwright
UA={'win':'Mozilla/5.0 (Windows NT 10.0; Win64; x64) Chrome/140','and':'Mozilla/5.0 (Linux; Android 16; Pixel 10) Chrome/140 Mobile','ios':'Mozilla/5.0 (iPhone; CPU iPhone OS 19_0 like Mac OS X) Safari/604'}
with sync_playwright() as p:
    b=p.chromium.launch(executable_path=os.environ.get('CHROME','/usr/bin/google-chrome'))
    for k,u in UA.items():
        g=b.new_context(user_agent=u,viewport={'width':1000 if k=='win' else 412,'height':900}).new_page(); e=[]; g.on('pageerror',lambda x:e.append(str(x)))
        g.goto('http://127.0.0.1:8899/index.html#abcde-abcde-abcde-abcde'); g.wait_for_timeout(400); print(k,g.get_attribute('#g','href'),g.is_visible('#g'),'|',g.inner_text('#v'),'|',g.input_value('#l')[-24:],'| fits',g.evaluate('document.documentElement.scrollWidth<=innerWidth'),e); g.screenshot(path=f'/tmp/mob/st_{k}.png')
