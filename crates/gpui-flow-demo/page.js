{
  const $ = (selector) => document.querySelector(selector);

  /** Resolves once the script that Trunk adds has run, see Trunk.toml. */
  const flowUrls = new Promise((resolve) => {
    if (window.flowUrls) resolve(window.flowUrls);
    else addEventListener('flowurls', () => resolve(window.flowUrls), { once: true });
  });
  const loadFlow = async () => {
    const { js, wasm } = await flowUrls;
    const flow = await import(js);
    await flow.default({ module_or_path: wasm });
    return flow;
  };

  const showExample = () => {
    const links = [...document.querySelectorAll('.examples-nav a[href^="?"]')];
    const current = links.find((link) => link.search === `?example=${example}`) ?? links[0];
    current.setAttribute('aria-current', 'page');
    document.title = `${current.textContent} example of gpui-flow`;
    const name = new URLSearchParams(current.search).get('example');
    $('#source').href =
      `https://github.com/alexnguyen03/gpui-flow/blob/main/crates/gpui-flow/examples/${name}.rs`;
    loadFlow().catch((error) => {
      console.error(error);
      $('#loading').textContent = 'This example could not start in your browser.';
    });
  };

  // `ThemeTokens` in the order of `set_theme` in src/hero.rs
  const tokenNames = ['background', 'surface', 'border', 'text', 'muted', 'accent'];
  const themes = {
    'One Light': ['#fafafa', '#ffffff', '#c9c9ca', '#242529', '#6b6c72', '#4a66d6'],
    'One Dark': ['#282c33', '#2f343e', '#5b6372', '#dce0e5', '#a9afbc', '#74ade8'],
    'Solarized Light': ['#fdf6e3', '#eee8d5', '#93a1a1', '#586e75', '#839496', '#268bd2'],
    'Solarized Dark': ['#002b36', '#073642', '#586e75', '#93a1a1', '#839496', '#268bd2'],
    Dracula: ['#282a36', '#343746', '#6272a4', '#f8f8f2', '#8494c6', '#ff79c6'],
    Nord: ['#2e3440', '#3b4252', '#616e88', '#e5e9f0', '#8995ad', '#88c0d0'],
    'Gruvbox Light': ['#fbf1c7', '#ebdbb2', '#a89984', '#3c3836', '#7c6f64', '#af3a03'],
  };

  const svg = (name, attributes, text) => {
    const element = document.createElementNS('http://www.w3.org/2000/svg', name);
    for (const [key, value] of Object.entries(attributes)) element.setAttribute(key, value);
    if (text) element.textContent = text;
    return element;
  };

  /** The nodes of src/hero.rs. */
  const drawPicture = () => {
    const nodes = [
      [120, 0, 'git-merge', 'Merge to main', 'A pull request lands'],
      [0, 120, 'braces', 'Format', 'cargo fmt --check'],
      [240, 120, 'flask-conical', 'Test', 'Three platforms'],
      [120, 240, 'hammer', 'Build', 'trunk build'],
      [120, 360, 'rocket', 'Deploy', 'This page'],
    ];
    for (const [i, [x, y, icon, name, detail]] of nodes.entries()) {
      const node = svg('g', { transform: `translate(${x} ${y})` });
      node.append(
        svg('rect', { width: 180, height: 50, rx: 6, class: i ? 'node' : 'node active' }),
        svg('use', { href: `#${icon}`, x: 12, y: 17, width: 16, height: 16, class: 'icon' }),
        svg('text', { x: 36, y: 22, 'font-size': 14 }, name),
        svg('text', { x: 36, y: 39, 'font-size': 12 }, detail),
        svg('circle', { cx: 90, cy: 50, r: 4 }),
      );
      if (i) node.append(svg('circle', { cx: 90, cy: 0, r: 4 }));
      $('.picture').append(node);
    }
  };

  const showHome = () => {
    let flow;
    let theme;
    const setTheme = (name) => {
      theme = name;
      const colors = themes[name];
      tokenNames.forEach((token, i) => {
        document.documentElement.style.setProperty(`--${token}`, colors[i]);
      });
      $(`.themes [value="${name}"]`).checked = true;
      const lines = tokenNames.map((token, i) => {
        const line = document.createElement('span');
        const swatch = document.createElement('i');
        swatch.style.background = colors[i];
        line.append(`    ${token}: `, swatch, `rgb(0x${colors[i].slice(1)}).into(),\n`);
        return line;
      });
      $('#tokens').replaceChildren(
        `// ${name}\nlet theme = FlowTheme::from(ThemeTokens {\n`,
        ...lines,
        '    radius: px(6.0),\n});',
      );
      flow?.set_theme(...colors.map((color) => parseInt(color.slice(1), 16)));
    };

    for (const [name, [background, surface, border, text, , accent]] of Object.entries(themes)) {
      const label = document.createElement('label');
      label.style.cssText = `--background: ${background}; --surface: ${surface}; --border: ${border}; --text: ${text}; --accent: ${accent}`;
      const input = document.createElement('input');
      Object.assign(input, { type: 'radio', name: 'theme', value: name });
      const drawing = svg('svg', { viewBox: '0 0 72 26', 'aria-hidden': 'true' });
      drawing.append(
        svg('path', { d: 'M28 7C42 7 30 19 44 19' }),
        svg('rect', { x: 1, y: 1, width: 27, height: 12, rx: 3 }),
        svg('rect', { x: 44, y: 13, width: 27, height: 12, rx: 3, class: 'active' }),
      );
      label.append(input, drawing, name);
      $('.themes').append(label);
    }
    let chosen = false;
    $('.themes').addEventListener('change', (event) => {
      chosen = true;
      setTheme(event.target.value);
    });
    const dark = matchMedia('(prefers-color-scheme: dark)');
    const followSystem = () => chosen || setTheme(dark.matches ? 'One Dark' : 'One Light');
    dark.addEventListener('change', followSystem);
    drawPicture();
    followSystem();

    for (const block of document.querySelectorAll('.copyable')) {
      const button = document.createElement('button');
      const draw = (icon) => {
        const image = svg('svg', { class: 'icon', 'aria-hidden': 'true' });
        image.append(svg('use', { href: `#${icon}` }));
        button.replaceChildren(image);
        button.setAttribute('aria-label', icon === 'check' ? 'Copied' : 'Copy');
      };
      button.type = 'button';
      button.addEventListener('click', async () => {
        await navigator.clipboard.writeText(block.querySelector('code').textContent);
        draw('check');
        setTimeout(draw, 1500, 'copy');
      });
      draw('copy');
      block.append(button);
    }

    // gpui-flow has no touch support yet, so phones keep the picture and save the download
    if (!matchMedia('(any-pointer: fine)').matches) {
      $('.hint').textContent = 'On a computer, this flow is live and you can edit it.';
      return;
    }
    $('.hint').textContent = 'Loading the live flow…';
    const stage = $('.stage');
    // the wheel scrolls the page, and zooms only with ctrl or cmd or by pinching
    stage.addEventListener(
      'wheel',
      (event) => {
        if (!event.ctrlKey && !event.metaKey) event.stopPropagation();
      },
      { capture: true },
    );
    // gpui adds its canvas to the body
    new MutationObserver(() => {
      const canvas = $('body > canvas');
      if (canvas) stage.prepend(canvas);
    }).observe(document.body, { childList: true });

    const start = async () => {
      flow = await loadFlow();
      setTheme(theme);
      const still = matchMedia('(prefers-reduced-motion: reduce)').matches;
      new IntersectionObserver(([entry]) => {
        flow.set_playing(entry.isIntersecting && !still);
      }).observe(stage);
    };
    // called by src/hero.rs when the first frame is drawn
    window.flowDrawn = () => {
      stage.classList.add('live');
      // gpui takes the focus when it starts, which would keep keys from scrolling the page
      if (document.activeElement?.matches('body > textarea')) document.activeElement.blur();
      $('.hint').textContent = 'Live: drag a node, or pull a new edge from a dot.';
    };
    start().catch((error) => {
      console.error(error);
      $('.hint').textContent = 'The live flow could not start in your browser.';
    });
  };

  if (example === null) showHome();
  else showExample();
}
