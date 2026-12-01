import type { MonsterTemplate, SheetAction } from './protocol';

export interface ConvertedEntryInput {
  id: string;
  category: string;
  name: string;
  data: Record<string, unknown>;
  mechanics: Record<string, unknown>;
}

export interface ConvertedManualPayload {
  title: string;
  version: string;
  author: string;
  description: string;
  entries: ConvertedEntryInput[];
  monsters: MonsterTemplate[];
}

const FIVE_E_KEYS = [
  'spell',
  'monster',
  'item',
  'baseitem',
  'feat',
  'race',
  'background',
  'condition',
  'action',
] as const;

const SCHOOL_MAP: Record<string, string> = {
  A: 'Abjuración',
  C: 'Conjuración',
  D: 'Adivinación',
  E: 'Encantamiento',
  V: 'Evocación',
  I: 'Ilusión',
  N: 'Nigromancia',
  T: 'Transmutación',
};

const SIZE_MAP: Record<string, number> = {
  T: 1,
  S: 1,
  M: 1,
  L: 2,
  H: 3,
  G: 4,
};

const CR_XP_MAP: Record<string, number> = {
  '0': 10,
  '1/8': 25,
  '1/4': 50,
  '1/2': 100,
  '1': 200,
  '2': 450,
  '3': 700,
  '4': 1100,
  '5': 1800,
  '6': 2300,
  '7': 2900,
  '8': 3900,
  '9': 5000,
  '10': 5900,
  '11': 7200,
  '12': 8400,
  '13': 10000,
  '14': 11500,
  '15': 13000,
  '16': 15000,
  '17': 18000,
  '18': 20000,
  '19': 22000,
  '20': 25000,
  '21': 33000,
  '22': 41000,
  '23': 50000,
  '24': 62000,
  '25': 75000,
  '26': 90000,
  '27': 105000,
  '28': 120000,
  '29': 135000,
  '30': 155000,
};

/**
 * Limpia etiquetas enriquecidas de 5e.tools como `{@damage 8d6}`, `{@hit 5}`, `{@dc 15}`, `{@spell fireball|phb}`.
 */
export function stripFiveEToolsTags(text: string): string {
  if (!text) return '';
  return text
    .replace(/\{@hit\s+([+-]?\d+)\}/gi, (_, n: string) => (n.startsWith('-') ? n : `+${n}`))
    .replace(/\{@dc\s+(\d+)\}/gi, 'CD $1')
    .replace(/\{@atk\s+([^}]+)\}/gi, (_, kind: string) => {
      const k = kind.toLowerCase();
      if (k.includes('mw') && k.includes('rw')) return 'Ataque arma c/c o dist.:';
      if (k.includes('mw')) return 'Ataque arma c/c:';
      if (k.includes('rw')) return 'Ataque arma a distancia:';
      if (k.includes('ms')) return 'Ataque conjuro c/c:';
      if (k.includes('rs')) return 'Ataque conjuro a distancia:';
      return 'Ataque:';
    })
    .replace(/\{@h\}/gi, 'Impacto: ')
    .replace(/\{@damage\s+([^}|]+)(?:\|[^}]*)?\}/gi, '$1')
    .replace(/\{@dice\s+([^}|]+)(?:\|[^}]*)?\}/gi, '$1')
    .replace(/\{@[a-zA-Z]+\s+([^}|]+)(?:\|[^}]*)?\}/g, '$1');
}

function flattenEntries(raw: unknown): string {
  if (!raw) return '';
  if (typeof raw === 'string') return stripFiveEToolsTags(raw);
  if (Array.isArray(raw)) {
    return raw
      .map((item) => flattenEntries(item))
      .filter((s) => s.length > 0)
      .join('\n');
  }
  if (typeof raw === 'object') {
    const obj = raw as Record<string, unknown>;
    const head = typeof obj.name === 'string' ? `${stripFiveEToolsTags(obj.name)}: ` : '';
    const body = flattenEntries(obj.entries ?? obj.items ?? '');
    return `${head}${body}`.trim();
  }
  return '';
}

function slug(text: string): string {
  return text
    .toLowerCase()
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-|-$/g, '');
}

export function isFiveEToolsPayload(obj: unknown): obj is Record<string, unknown> {
  if (!obj || typeof obj !== 'object' || Array.isArray(obj)) return false;
  const rec = obj as Record<string, unknown>;
  return FIVE_E_KEYS.some((k) => Array.isArray(rec[k]));
}

function parseSpellTime(timeVal: unknown): string {
  if (!Array.isArray(timeVal) || timeVal.length === 0) return '';
  const first = timeVal[0] as Record<string, unknown>;
  if (!first || typeof first !== 'object') return '';
  return `${first.number ?? 1} ${String(first.unit ?? 'acción')}`.trim();
}

function parseSpellRange(rangeVal: unknown): string {
  if (!rangeVal || typeof rangeVal !== 'object') return '';
  const r = rangeVal as Record<string, unknown>;
  const dist = r.distance as Record<string, unknown> | undefined;
  if (!dist) return String(r.type ?? '');
  if (dist.amount !== undefined) return `${dist.amount} ${String(dist.type ?? 'ft')}`;
  return String(dist.type ?? '');
}

function extractFirstDamage(text: string): string {
  const m = text.match(/(\d+d\d+(?:\s*[+-]\s*\d+)?)/i);
  return m ? m[1].replace(/\s+/g, '') : '';
}

function parseMonsterAc(acVal: unknown): number {
  if (typeof acVal === 'number') return acVal;
  if (Array.isArray(acVal) && acVal.length > 0) {
    const first = acVal[0];
    if (typeof first === 'number') return first;
    if (first && typeof first === 'object' && typeof (first as Record<string, unknown>).ac === 'number') {
      return Number((first as Record<string, unknown>).ac);
    }
  }
  return 12;
}

function parseMonsterSpeed(speedVal: unknown): number {
  if (!speedVal || typeof speedVal !== 'object') return 30;
  const sp = speedVal as Record<string, unknown>;
  const walk = sp.walk;
  if (typeof walk === 'number') return walk;
  if (walk && typeof walk === 'object' && typeof (walk as Record<string, unknown>).number === 'number') {
    return Number((walk as Record<string, unknown>).number);
  }
  return 30;
}

function parseMonsterCr(crVal: unknown): string {
  if (typeof crVal === 'string') return crVal;
  if (typeof crVal === 'number') return String(crVal);
  if (crVal && typeof crVal === 'object' && typeof (crVal as Record<string, unknown>).cr === 'string') {
    return String((crVal as Record<string, unknown>).cr);
  }
  return '1';
}

function parseMonsterActions(rawActions: unknown): SheetAction[] {
  if (!Array.isArray(rawActions)) return [];
  const out: SheetAction[] = [];
  rawActions.forEach((act, idx) => {
    if (!act || typeof act !== 'object') return;
    const rec = act as Record<string, unknown>;
    const rawName = String(rec.name ?? `Acción ${idx + 1}`);
    if (rawName.toLowerCase().includes('multiattack')) return;
    const textRaw = Array.isArray(rec.entries) ? rec.entries.map((e) => String(e)).join(' ') : '';
    const hitMatch = textRaw.match(/\{@hit\s+([+-]?\d+)\}/i);
    const dmgMatch = textRaw.match(/\{@damage\s+([^}|]+)/i);
    const rechargeMatch = rawName.match(/\{@recharge(?:\s+(\d+))?\}/i);
    const cleanName = stripFiveEToolsTags(rawName).replace(/\s*\(Recharge[^)]*\)/i, '').trim();

    out.push({
      id: `5et-act-${idx}-${slug(cleanName) || 'act'}`,
      name: cleanName || `Ataque ${idx + 1}`,
      attack_bonus: hitMatch ? Number(hitMatch[1]) : 0,
      damage_formula: dmgMatch ? dmgMatch[1].replace(/\s+/g, '') : '',
      multiattack_reps: 0,
      recharge: rechargeMatch ? (rechargeMatch[1] ? `${rechargeMatch[1]}-6` : '6') : null,
      recharged: true,
    });
  });
  return out;
}

export function convertFiveEToolsJson(
  raw: Record<string, unknown>,
  fallbackTitle = 'Importación 5e.tools'
): ConvertedManualPayload {
  const entries: ConvertedEntryInput[] = [];
  const monsters: MonsterTemplate[] = [];
  const prefix = `5et-${Date.now().toString(36)}`;

  // 1. Conjuros (spell[])
  if (Array.isArray(raw.spell)) {
    raw.spell.forEach((spRaw, idx) => {
      if (!spRaw || typeof spRaw !== 'object') return;
      const sp = spRaw as Record<string, unknown>;
      const name = String(sp.name ?? `Conjuro ${idx + 1}`);
      const level = Number(sp.level ?? 0);
      const schoolCode = String(sp.school ?? '').toUpperCase();
      const school = SCHOOL_MAP[schoolCode] ?? schoolCode;
      const desc = flattenEntries(sp.entries);
      const durationArr = Array.isArray(sp.duration) ? sp.duration : [];
      const concentration = durationArr.some(
        (d) => d && typeof d === 'object' && Boolean((d as Record<string, unknown>).concentration)
      );
      const saveArr = Array.isArray(sp.savingThrow) ? sp.savingThrow : [];
      const save_ability =
        saveArr.length > 0 ? String(saveArr[0]).slice(0, 3).toUpperCase() : '';
      const damage_formula = extractFirstDamage(desc);

      entries.push({
        id: `${prefix}-sp-${idx}-${slug(name)}`,
        category: 'spell',
        name,
        data: {
          level,
          school,
          casting_time: parseSpellTime(sp.time),
          range: parseSpellRange(sp.range),
          concentration,
          damage_formula,
          save_ability,
          description: desc || 'Importado desde formato 5e.tools.',
          source: sp.source ?? '5e.tools',
        },
        mechanics: concentration ? { concentration: true } : {},
      });
    });
  }

  // 2. Monstruos (monster[])
  if (Array.isArray(raw.monster)) {
    raw.monster.forEach((mRaw, idx) => {
      if (!mRaw || typeof mRaw !== 'object') return;
      const m = mRaw as Record<string, unknown>;
      const name = String(m.name ?? `Criatura ${idx + 1}`);
      const cr = parseMonsterCr(m.cr);
      const hpObj = (m.hp && typeof m.hp === 'object' ? m.hp : {}) as Record<string, unknown>;
      const sizeArr = Array.isArray(m.size) ? m.size : ['M'];
      const sizeCode = String(sizeArr[0] ?? 'M').toUpperCase();
      const rawType =
        typeof m.type === 'string'
          ? m.type
          : m.type && typeof m.type === 'object'
            ? String((m.type as Record<string, unknown>).type ?? 'Monstruo')
            : 'Monstruo';
      const sensesText = Array.isArray(m.senses) ? m.senses.join(' ') : '';
      const dvMatch = sensesText.match(/darkvision\s+(\d+)/i);
      const traitsList = Array.isArray(m.trait) ? flattenEntries(m.trait) : '';

      monsters.push({
        id: `${prefix}-mon-${idx}-${slug(name)}`,
        name,
        creature_type: rawType,
        cr,
        xp: CR_XP_MAP[cr] ?? 100,
        size: SIZE_MAP[sizeCode] ?? 1,
        color: '#dc2626',
        avatar: null,
        ac: parseMonsterAc(m.ac),
        hp_avg: Number(hpObj.average ?? 15),
        hp_formula: String(hpObj.formula ?? '2d8+2'),
        speed: parseMonsterSpeed(m.speed),
        darkvision_ft: dvMatch ? Number(dvMatch[1]) : 0,
        str: Number(m.str ?? 10),
        dex: Number(m.dex ?? 10),
        con: Number(m.con ?? 10),
        int: Number(m.int ?? 10),
        wis: Number(m.wis ?? 10),
        cha: Number(m.cha ?? 10),
        traits: traitsList || `Fuente: ${String(m.source ?? '5e.tools')}`,
        actions: parseMonsterActions(m.action),
        is_builtin: false,
      });
    });
  }

  // 3. Objetos (item[] / baseitem[])
  const rawItems = [
    ...(Array.isArray(raw.item) ? raw.item : []),
    ...(Array.isArray(raw.baseitem) ? raw.baseitem : []),
  ];
  rawItems.forEach((itRaw, idx) => {
    if (!itRaw || typeof itRaw !== 'object') return;
    const it = itRaw as Record<string, unknown>;
    const name = String(it.name ?? `Objeto ${idx + 1}`);
    const desc = flattenEntries(it.entries);
    entries.push({
      id: `${prefix}-it-${idx}-${slug(name)}`,
      category: 'item',
      name,
      data: {
        type: String(it.type ?? 'Equipo'),
        rarity: String(it.rarity ?? 'Común'),
        attunement: Boolean(it.reqAttune),
        value_gp: typeof it.value === 'number' ? Math.round(it.value / 100) : 0,
        description: desc || `${String(it.rarity ?? 'Objeto')} (${String(it.source ?? '5e.tools')}).`,
      },
      mechanics: {},
    });
  });

  // 4. Dotes (feat[]), Razas (race[]), Trasfondos (background[]), Condiciones (condition[]), Acciones (action[])
  const simpleMappings: { key: string; category: string }[] = [
    { key: 'feat', category: 'feat' },
    { key: 'race', category: 'race' },
    { key: 'background', category: 'background' },
    { key: 'condition', category: 'condition' },
    { key: 'action', category: 'rule' },
  ];
  for (const mapDef of simpleMappings) {
    const arr = raw[mapDef.key];
    if (!Array.isArray(arr)) continue;
    arr.forEach((itemRaw, idx) => {
      if (!itemRaw || typeof itemRaw !== 'object') return;
      const item = itemRaw as Record<string, unknown>;
      const name = String(item.name ?? `${mapDef.category} ${idx + 1}`);
      const desc = flattenEntries(item.entries);
      entries.push({
        id: `${prefix}-${mapDef.category}-${idx}-${slug(name)}`,
        category: mapDef.category,
        name,
        data: {
          description: desc || `Importado desde ${String(item.source ?? '5e.tools')}.`,
          traits: desc,
          source: item.source ?? '5e.tools',
        },
        mechanics: {},
      });
    });
  }

  return {
    title:
      typeof raw.title === 'string' && raw.title.trim()
        ? raw.title.trim()
        : `${fallbackTitle} (${entries.length} entradas, ${monsters.length} criaturas)`,
    version: '5e.tools',
    author: 'Importador 5e.tools',
    description: `Importado automáticamente desde formato 5e.tools: ${entries.length} entradas de compendio y ${monsters.length} criaturas de bestiario.`,
    entries,
    monsters,
  };
}
