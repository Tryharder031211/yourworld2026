/* =============================================================================
   core/i18n.js — Hệ thống đa ngôn ngữ 20 thứ tiếng (mặc định Tiếng Việt 'vi').
   • Chọn ngôn ngữ ngay tại Màn hình Khởi động (Start) và đổi trực tiếp trong Cài đặt.
   • Lưu bền vững trong localStorage ('lc_lang') + đồng bộ Core.s.lang.
   • Tự động dịch cả text node, placeholder, title, SVG <text>, toast & tiêu đề trang
     kèm hỗ trợ RTL cho Tiếng Ả Rập (ar) mà vẫn giữ nguyên tọa độ sân game (LTR).
   ============================================================================= */
'use strict';

const I18N = {
  KEY: 'lc_lang',
  code: 'vi',
  _map: new Map(),
  _ls: [],
  _obs: null,
  _busy: false,
  _origText: new WeakMap(),
  _lastText: new WeakMap(),
  _origAttr: new WeakMap(),
  _lastAttr: new WeakMap(),

  get LANGS(){ return window.LC_LANGS || [{ code:'vi', badge:'VI', native:'Tiếng Việt', en:'Vietnamese', rtl:false }]; },
  meta(c){ return this.LANGS.find(l => l.code === (c || this.code)) || this.LANGS[0]; },
  dyn(c){ return (window.LC_I18N_DYN && (window.LC_I18N_DYN[c || this.code] || window.LC_I18N_DYN.en)) || {}; },
  isRTL(c){ return !!this.meta(c).rtl; },

  init(){
    let saved = 'vi';
    try { saved = localStorage.getItem(this.KEY) || saved; } catch (_) {}
    if (!this.LANGS.some(l => l.code === saved)) saved = 'vi';
    this.code = saved;
    this._rebuildMap();
    this._applyDocMeta();
  },

  _rebuildMap(){
    this._map = new Map();
    if (this.code === 'vi') return;
    const keys = window.LC_I18N_KEYS || [];
    const pack = (window.LC_I18N_PACKS && window.LC_I18N_PACKS[this.code]) || [];
    const enPack = (window.LC_I18N_PACKS && window.LC_I18N_PACKS.en) || [];
    for (let i = 0; i < keys.length; i++) {
      const k = keys[i], v = pack[i] || enPack[i] || k;
      if (k && v) this._map.set(k, v);
    }
    const dKeys = window.LC_I18N_DECOR_KEYS || [];
    const dPack = (window.LC_I18N_DECOR && window.LC_I18N_DECOR[this.code]) || [];
    const dEn = (window.LC_I18N_DECOR && window.LC_I18N_DECOR.en) || [];
    for (let i = 0; i < dKeys.length; i++) {
      const k = dKeys[i], v = dPack[i] || dEn[i] || k;
      if (k && v) this._map.set(k, v);
    }
  },

  _applyDocMeta(){
    const m = this.meta();
    document.documentElement.lang = m.code;
    document.documentElement.dir = m.rtl ? 'rtl' : 'ltr';
    const pg = document.body && document.body.dataset ? document.body.dataset.page : '';
    const titles = {
      index: 'Lừa Chill — ' + (this.code === 'vi' ? 'Sống khỏe thời số (SDG 3)' : this.tr('Sống khỏe thời số') + ' (SDG 3)'),
      health: this.tr('Sức Khỏe Số') + ' — Lừa Chill',
      tycoon: this.tr('Nội thất') + ' — Lừa Chill',
      fomo: this.tr('Khu Shopping & Giải Trí') + ' — Lừa Chill'
    };
    if (pg && titles[pg]) document.title = titles[pg];
  },

  on(fn){ this._ls.push(fn); return () => { this._ls = this._ls.filter(x => x !== fn); }; },
  emit(){ this._ls.slice().forEach(f => { try { f(this.code); } catch (e) { console.error(e); } }); },

  set(code, opts = {}){
    if (!this.LANGS.some(l => l.code === code)) return;
    this.code = code;
    try { localStorage.setItem(this.KEY, code); } catch (_) {}
    if (typeof Core !== 'undefined' && Core.s) {
      Core.s.lang = code;
      Core.save();
    }
    this._rebuildMap();
    this._applyDocMeta();
    this.applyDOM(document.body);
    this.emit();
    if (!opts.silent && typeof UI !== 'undefined' && UI.toast) {
      const m = this.meta();
      UI.toast(`${sv(IP.globe, 16)} ${U.esc(m.native)} (${m.badge})`);
    }
  },

  /* Dịch một chuỗi bất kỳ (giữ khoảng trắng đầu/cuối, khớp chính xác + mẫu động + phân đoạn ' • ') */
  tr(raw){
    if (this.code === 'vi' || raw == null) return raw == null ? '' : String(raw);
    const s = String(raw);
    const mPad = s.match(/^(\s*)([\s\S]*?)(\s*)$/);
    if (!mPad || !mPad[2]) return s;
    const pre = mPad[1], core = mPad[2], post = mPad[3];
    return pre + this._trCore(core) + post;
  },

  _trCore(str){
    if (!str || this.code === 'vi') return str;
    const exact = this._map.get(str);
    if (exact) return exact;

    /* Tách dấu khóa/biểu tượng đầu dòng như "🔒 Phòng khách • 180" hoặc "↻ Đổi" */
    const lead = str.match(/^([🔒🔓↻🔔🌙☀️🌿🎉⚠✓×+•\-–—\s]+)(.+)$/);
    if (lead && lead[2] && lead[2] !== str) {
      const inner = this._trCore(lead[2].trim());
      if (inner !== lead[2].trim()) return lead[1] + inner;
    }

    /* Chuỗi ghép dạng "A • B • C" */
    if (str.includes(' • ')) {
      const parts = str.split(' • ');
      let changed = false;
      const mapped = parts.map(p => {
        const t = this._trCore(p.trim());
        if (t !== p.trim()) changed = true;
        return t;
      });
      if (changed) return mapped.join(' • ');
    }

    const D = this.dyn();
    const t = k => this._map.get(k) || k;
    let m;

    if ((m = str.match(/^Chào mừng trở lại,\s*(.+)!$/))) return `${t('Chào mừng trở lại,')} ${m[1]}!`;
    if ((m = str.match(/^Còn\s+([0-9h:]+)\s+đến giờ ngủ$/))) return `${D.left} ${m[1]} ${D.leftToBed}`;
    if ((m = str.match(/^Lưu giờ ngủ\s*\(([^)]+)\)$/))) return `${D.saveSleep} (${m[1]})`;
    if ((m = str.match(/^Dậy dự kiến:\s*(\S+)\s*\(ngủ đủ\s*(\d+)h\)$/))) return `${D.wake} ${m[1]} (${D.sleep} ${m[2]}${D.hours})`;
    if ((m = str.match(/^Điểm danh:\s*(.+)$/))) return `${D.checkin} ${m[1]}`;
    if ((m = str.match(/^Điểm danh\s*\+(\d+)\s*Gem$/))) return `${t('Điểm danh')} +${m[1]} Gem`;
    if ((m = str.match(/^Điểm danh\s*\(khung (\d+) tiếng\)$/))) return `${t('Điểm danh')} (${m[1]}${D.hours})`;
    if ((m = str.match(/^Điểm danh\s*\(([^)]+)\)$/))) return `${t('Điểm danh')} (${m[1]})`;
    if ((m = str.match(/^Ngủ đủ\s*(\d+)\s*tiếng:\s*(.+)$/))) return `${D.sleep} ${m[1]}${D.hours}: ${m[2]}`;
    if ((m = str.match(/^Ngủ đủ\s*(\d+)\s*tiếng:?$/))) return `${D.sleep} ${m[1]}${D.hours}:`;
    if ((m = str.match(/^Ngủ ngon\s*(\d+)\s*ngày$/))) return `${t('Ngủ Ngon')} ${m[1]} ${D.day}`;
    if ((m = str.match(/^(\d+)\s*ngày$/))) return `${m[1]} ${D.day}`;
    if (str === 'ngày') return D.day;
    if ((m = str.match(/^\+(\d+)\s*ấm cúng$/))) return `+${m[1]} ${D.comfort}`;
    if ((m = str.match(/^~(\d+)p\s*nữa$/))) return `~${m[1]}${D.min} ${D.more}`;
    if ((m = str.match(/^Thu\s*(\d+)$/))) return `${D.collect} ${m[1]}`;
    if ((m = str.match(/^Đã bán\s*(.+)$/))) return `${D.sold} ${m[1]}`;
    if ((m = str.match(/^(\d+)p\s*\/\s*(\d+)p$/))) return `${m[1]}${D.min} / ${m[2]}${D.min}`;
    if ((m = str.match(/^(\d+)\s*phút$/))) return `${m[1]} ${D.mins}`;
    if ((m = str.match(/^Còn\s*(\d+)p$/))) return `${D.left} ${m[1]}${D.min}`;
    if ((m = str.match(/^(\d+)\/(\d+)\s*Quest$/))) return `${m[1]}/${m[2]} ${D.quests}`;
    if ((m = str.match(/^(\d+)\s*nhóm đang mở$/))) return `${m[1]} ${D.groups} (${D.open})`;
    if ((m = str.match(/^(\d+)\/(\d+)\s*nhóm khóa$/))) return `${m[1]}/${m[2]} ${D.groups} (${D.locked})`;
    if ((m = str.match(/^(\d+)\s*app đang canh$/))) return `${m[1]} ${D.apps} (${D.inUse})`;
    if ((m = str.match(/^(\d+)\/(\d+)\s*app khóa$/))) return `${m[1]}/${m[2]} ${D.apps} (${D.locked})`;
    if ((m = str.match(/^Khóa ngủ\s*(.+)$/))) return `${t('Giấc ngủ')} ${m[1]}`;
    if ((m = str.match(/^Lời mời\s*\((\d+)\)$/))) return `${D.invite} (${m[1]})`;
    if ((m = str.match(/^Mở phòng\s*\((\d+)\s*Gem\)$/))) return `${D.openRoom} (${m[1]} Gem)`;
    if ((m = str.match(/^Mở rộng:\s*(.+)$/))) return `${D.openRoom}: ${this._trCore(m[1])}`;
    if ((m = str.match(/^Bắt đầu tháng #(\d+)$/))) return `${D.startMonth} #${m[1]}`;
    if ((m = str.match(/^Tổng thời gian toàn máy hôm nay:\s*$/))) return `${D.totalUsed} `;
    if ((m = str.match(/^Tổng thời gian toàn máy hôm nay:\s*(\d+)\s*phút$/))) return `${D.totalUsed} ${m[1]} ${D.mins}`;
    if ((m = str.match(/^1\/3 đang bật$/))) return `1/3 ${D.inUse}`;
    if ((m = str.match(/^(\d+)\/(\d+)\s*app$/))) return `${m[1]}/${m[2]} ${D.apps}`;
    if ((m = str.match(/^Xe\s*\(\s*(\d+)\s*\)$/))) return `${t('Giỏ hàng')} (${m[1]})`;
    if ((m = str.match(/^Dọn\s*\((.+)\)$/))) return `${t('Dọn')} (${m[1]})`;
    if ((m = str.match(/^Ngày\s*$/))) return `${D.dayOf} `;
    if ((m = str.match(/^\/30\s*•\s*Tháng\s*#(\d+)$/))) return `/30 • ${D.month} #${m[1]}`;
    if ((m = str.match(/^Nhắc đến giờ đi ngủ\s*\(([^)]+)\)$/))) return `${t('Giấc ngủ')} (${m[1]})`;
    if ((m = str.match(/^Nhắc giờ thức dậy\s*\(([^)]+)\)$/))) return `${t('Nhắc giờ thức dậy')} (${m[1]})`;
    if ((m = str.match(/^Cuộc gọi khẩn cấp\s*\(([^)]+)\)$/))) return `${t('Cuộc gọi khẩn cấp')} (${m[1]})`;
    if ((m = str.match(/^Giai đoạn:\s*(.+)$/))) return `${this._trCore(m[1])}`;
    if ((m = str.match(/^Năng lượng\s*(\d+)%$/))) return `⚡ ${m[1]}%`;
    if ((m = str.match(/^(\d+)p\s*hôm nay$/))) return `${m[1]}${D.min} ${D.today}`;
    if ((m = str.match(/^Đã dùng toàn máy hôm nay:\s*$/))) return `${D.used} (${D.today}): `;
    if ((m = str.match(/^Đang bật duy nhất:\s*$/))) return `${t('ĐANG BẬT ✓')}: `;
    if ((m = str.match(/^Chế độ khóa đang bật \(1\/3\):\s*$/))) return `${t('Chế độ khóa riêng biệt (Chỉ bật 1 chế độ)')}: `;
    if ((m = str.match(/^Chế độ chặn đang bật \(1\/3\):\s*$/))) return `${t('Chế độ khóa riêng biệt (Chỉ bật 1 chế độ)')}: `;
    if ((m = str.match(/^Lịch ngủ:\s*$/))) return `${t('Giấc ngủ')}: `;
    if ((m = str.match(/^Tắt máy trước\s+(\S+)\s+để sáng mai nhận buff \+20% Gem\.$/))) return `${t('Tắt máy trước')} ${m[1]} ${t('để sáng mai nhận buff +20% Gem.')}`;
    if ((m = str.match(/^Nhắc nhận Gem trong cửa sổ \d+ tiếng sau giờ dậy \(([^)]+)\)$/))) return `${t('Nhắc nhận Gem trong cửa sổ 8 tiếng sau giờ dậy')} (${m[1]})`;
    if ((m = str.match(/^Chế độ hiện tại:\s*(.+)$/))) return `${t('Chế độ hiện tại:')} ${this._trCore(m[1])}`;
    if ((m = str.match(/^\((Giờ thủ công)\)$/))) return `(${t('Giờ thủ công')})`;
    if ((m = str.match(/^TẮT(\.?)$/))) return `${t('TẮT')}${m[1]}`;
    if ((m = str.match(/^Chuỗi\s+(\d+)\s+ngày\s+\(×([0-9.]+)\)$/))) return `${t('Chuỗi')} ${m[1]} ${D.day} (×${m[2]})`;
    if ((m = str.match(/^Chuỗi\s+×([0-9.]+)$/))) return `${t('Chuỗi')} ×${m[1]}`;
    if ((m = str.match(/^Giờ vàng\s+\+(\d+)\s+Gem!$/))) return `${t('Giờ vàng')} +${m[1]} Gem!`;
    if ((m = str.match(/^\+(\d+)\s+XP lớn$/))) return `+${m[1]} XP`;
    if ((m = str.match(/^\+(\d+)\s+Gem\s*\/\s*mỗi bé$/))) return `+${m[1]} Gem / 🐾`;
    if ((m = str.match(/^(Sáng|Chiều|Bữa sáng|Bữa trưa|Bữa tối)\s+([0-9h–-]+)(\s*✓)?$/))) return `${t(m[1])} ${m[2]}${m[3] || ''}`;
    if ((m = str.match(/^SALE 0đ$/))) return 'SALE 0';
    if ((m = str.match(/^Android Native Kotlin \(.+\)$/))) return 'Android Native (Kotlin)';
    if ((m = str.match(/^iOS Native SwiftUI \(.+\)$/))) return 'iOS Native (SwiftUI)';
    if ((m = str.match(/^Desktop (.+) Electron \(.+\)$/))) return `Desktop ${m[1]} (Electron)`;
    if ((m = str.match(/^Chrome Extension \(.+\)$/))) return 'Chrome Extension';

    return str;
  },

  /* Dịch toàn bộ DOM con (giữ bản gốc tiếng Việt để chuyển qua lại 20 ngôn ngữ không bị lệch) */
  applyDOM(root){
    if (!root || this._busy) return;
    this._busy = true;
    try {
      const tw = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
      let node;
      while ((node = tw.nextNode())) {
        const p = node.parentElement;
        if (!p) continue;
        const tag = p.tagName;
        if (tag === 'SCRIPT' || tag === 'STYLE' || tag === 'CODE' || p.closest('[data-no-i18n]')) continue;
        const cur = node.nodeValue || '';
        if (!cur.trim()) continue;

        let orig = this._origText.get(node);
        const last = this._lastText.get(node);
        if (orig === undefined || cur !== last) {
          orig = cur;
          this._origText.set(node, orig);
        }
        const next = this.code === 'vi' ? orig : this.tr(orig);
        if (next !== cur) node.nodeValue = next;
        this._lastText.set(node, node.nodeValue);
      }

      /* Dịch placeholder và title trên input/button */
      const els = root.querySelectorAll ? root.querySelectorAll('[placeholder],[title]') : [];
      for (const el of els) {
        if (el.closest('[data-no-i18n]')) continue;
        for (const attr of ['placeholder', 'title']) {
          if (!el.hasAttribute(attr)) continue;
          const cur = el.getAttribute(attr) || '';
          if (!cur.trim()) continue;
          let map = this._origAttr.get(el);
          if (!map) { map = {}; this._origAttr.set(el, map); }
          let lmap = this._lastAttr.get(el);
          if (!lmap) { lmap = {}; this._lastAttr.set(el, lmap); }
          if (map[attr] === undefined || cur !== lmap[attr]) map[attr] = cur;
          const next = this.code === 'vi' ? map[attr] : this.tr(map[attr]);
          if (next !== cur) el.setAttribute(attr, next);
          lmap[attr] = el.getAttribute(attr);
        }
      }
    } finally {
      this._busy = false;
    }
  },

  startObserver(){
    if (this._obs || typeof MutationObserver === 'undefined') return;
    let scheduled = false;
    const pending = new Set();
    const flush = () => {
      scheduled = false;
      if (this.code === 'vi') { pending.clear(); return; }
      const batch = Array.from(pending);
      pending.clear();
      for (const n of batch) {
        if (n && n.isConnected) this.applyDOM(n.nodeType === 1 ? n : n.parentElement);
      }
    };
    this._obs = new MutationObserver(muts => {
      if (this._busy || this.code === 'vi') return;
      for (const m of muts) {
        if (m.type === 'childList') {
          m.addedNodes.forEach(n => { if (n.nodeType === 1 || n.nodeType === 3) pending.add(n); });
        } else if (m.type === 'characterData' && m.target) {
          pending.add(m.target);
        }
      }
      if (pending.size && !scheduled) {
        scheduled = true;
        Promise.resolve().then(flush);
      }
    });
    const target = document.getElementById('app') || document.body;
    if (target) this._obs.observe(target, { childList: true, subtree: true, characterData: true });
    if (this.code !== 'vi' && target) this.applyDOM(target);
  },

  /* ---------------- UI CHỌN NGÔN NGỮ (MÀN KHỞI ĐỘNG + CÀI ĐẶT) ---------------- */
  starterBarHTML(){
    const m = this.meta();
    return `<div class="lang-bar">
      <span class="ico">${sv(IP.globe, 20)}</span>
      <span class="grow" style="font-weight:800;font-size:13.5px" data-no-i18n>${this.code === 'vi' ? 'Ngôn ngữ / Language' : U.esc(this.tr('Ngôn ngữ')) + ' / Language'}</span>
      <button type="button" class="btn sm lang-btn" data-open-lang data-no-i18n>
        <span class="lang-code">${U.esc(m.badge)}</span>
        <span>${U.esc(m.native)}</span>
        <span style="opacity:.7">▾</span>
      </button>
    </div>`;
  },

  settingsCardHTML(){
    const cur = this.meta();
    const quickCodes = ['vi', 'en', 'zh', 'ja', 'ko', 'es'];
    const quick = quickCodes.map(c => this.meta(c));
    return `<div class="card" style="padding:12px;margin-bottom:10px">
      <div class="row" style="margin-bottom:8px;flex-wrap:wrap">
        ${sv(IP.globe, 18)}
        <b class="grow">${U.esc(this.tr('Ngôn ngữ'))}</b>
        <span class="tag moss" data-no-i18n>${U.esc(cur.badge)} • ${U.esc(cur.native)}</span>
      </div>
      <div class="lang-quick" data-no-i18n>
        ${quick.map(l => `<button type="button" class="btn sm ${l.code === cur.code ? 'mid' : ''}" data-pick-lang="${l.code}"><span class="lang-code">${l.badge}</span> ${U.esc(l.native)}</button>`).join('')}
      </div>
      <button type="button" class="btn sm full" style="margin-top:8px" data-open-lang>
        ${sv(IP.globe, 15)} ${U.esc(this.tr('Tất cả ngôn ngữ'))} (${this.LANGS.length})
      </button>
    </div>`;
  },

  bindLangUI(root, onPick){
    if (!root) return;
    root.querySelectorAll('[data-pick-lang]').forEach(b => {
      b.onclick = () => {
        this.set(b.dataset.pickLang);
        onPick && onPick(this.code);
      };
    });
    root.querySelectorAll('[data-open-lang]').forEach(b => {
      b.onclick = () => this.openPicker(onPick);
    });
  },

  openPicker(onPick){
    let q = '';
    const m = UI.modal(`<div class="row" style="margin-bottom:10px">
        ${sv(IP.globe, 24)}
        <h2 class="grow txt-accent">${U.esc(this.tr('Chọn ngôn ngữ'))}</h2>
        <span class="tag mid" data-no-i18n>${this.LANGS.length}</span>
        <button class="x-btn" data-x>${sv(IP.x, 16)}</button>
      </div>
      <input class="inp" id="langSearch" placeholder="${U.esc(this.tr('Tìm ngôn ngữ...'))}" style="margin-bottom:10px;font-size:14px">
      <div class="lang-grid" id="langList" data-no-i18n></div>`);
    const draw = () => {
      const needle = q.trim().toLowerCase();
      const items = this.LANGS.filter(l =>
        !needle ||
        l.native.toLowerCase().includes(needle) ||
        l.en.toLowerCase().includes(needle) ||
        l.code.toLowerCase().includes(needle) ||
        l.badge.toLowerCase().includes(needle)
      );
      const list = m.box.querySelector('#langList');
      list.innerHTML = items.map(l => {
        const on = l.code === this.code;
        return `<button type="button" class="lang-opt card ${on ? 'on' : ''}" data-lc="${l.code}">
          <span class="lang-code ${on ? 'on' : ''}">${l.badge}</span>
          <span class="grow" style="min-width:0;text-align:left">
            <b style="display:block;font-size:13.5px;line-height:1.2">${U.esc(l.native)}</b>
            <span class="muted" style="display:block;font-size:11px;line-height:1.15">${U.esc(l.en)}</span>
          </span>
          ${on ? '<b class="txt-accent">✓</b>' : ''}
        </button>`;
      }).join('') || `<p class="muted center" style="grid-column:1/-1;padding:12px">—</p>`;
      list.querySelectorAll('[data-lc]').forEach(b => {
        b.onclick = () => {
          this.set(b.dataset.lc);
          m.close();
          onPick && onPick(this.code);
        };
      });
    };
    draw();
    m.box.querySelector('[data-x]').onclick = () => m.close();
    const inp = m.box.querySelector('#langSearch');
    inp.oninput = () => { q = inp.value; draw(); };
  }
};

I18N.init();
