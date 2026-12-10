<script lang="ts">
  import { untrack } from 'svelte';
  import { escapeHtml, sanitizeMediaUrl } from '../lib/security';
  import {
    ARMORS_5E,
    SKILLS_5E,
    SPELL_POINT_COST,
    STARTER_SPELLS_5E,
    abilityMod,
    computeArmorClass,
    nextLevelXp,
    proficiencyForLevel,
    type AbilityKey,
  } from '../lib/dnd5e';
  import type {
    CharacterSheet,
    ClassResource,
    CompanionEntry,
    Currency,
    InventoryItem,
    MonsterTemplate,
    SheetAction,
    SpellEntry,
    SpellSlotLevel,
    Token,
  } from '../lib/protocol';

  interface Props {
    token: Token;
    bestiary?: MonsterTemplate[];
    onClose: () => void;
    onSave: (updates: {
      label: string;
      hp: number;
      max_hp: number;
      temp_hp: number;
      ac: number;
      vision_range: number;
      avatar: string | null;
      conditions: string[];
      sheet: CharacterSheet;
    }) => void;
    onRollFormula: (formula: string, contextLabel: string) => void;
    onRollInitiative: (token: Token, dexMod: number) => void;
    onChatNotice: (sender: string, text: string) => void;
    onSpawnCompanion?: (comp: CompanionEntry) => void;
  }

  let {
    token,
    bestiary = [],
    onClose,
    onSave,
    onRollFormula,
    onRollInitiative,
    onChatNotice,
    onSpawnCompanion,
  }: Props = $props();

  type SheetTab = 'main' | 'actions' | 'spells' | 'inventory' | 'companions';

  const initial = untrack(() => token);
  const initSheet = initial.sheet;

  let activeTab = $state<SheetTab>('main');

  let label = $state(initial.label);
  let hp = $state(initial.hp);
  let maxHp = $state(initial.max_hp);
  let tempHp = $state(initial.temp_hp ?? 0);
  let xp = $state(initSheet?.xp ?? 0);
  let ac = $state(initial.ac);
  let visionCells = $state(Math.round((initial.vision_range || 250) / 50));
  let avatar = $state<string | null>(initial.avatar);
  let conditions = $state<string[]>([...(initial.conditions ?? [])]);

  let level = $state(initSheet?.level ?? 1);
  let race = $state(initSheet?.race ?? '');
  let className = $state(initSheet?.class_name ?? '');
  let subclass = $state(initSheet?.subclass ?? '');
  let background = $state(initSheet?.background ?? '');
  let raceClass = $state(initSheet?.race_class ?? '');
  let hitDie = $state(initSheet?.hit_die ?? 8);
  let hitDiceUsed = $state(initSheet?.hit_dice_used ?? 0);

  let str = $state(initSheet?.str ?? 10);
  let dex = $state(initSheet?.dex ?? 10);
  let con = $state(initSheet?.con ?? 10);
  let intStat = $state(initSheet?.int ?? 10);
  let wis = $state(initSheet?.wis ?? 10);
  let cha = $state(initSheet?.cha ?? 10);
  let proficiency = $state(initSheet?.proficiency ?? proficiencyForLevel(initSheet?.level ?? 1));
  let speed = $state(initSheet?.speed ?? 30);

  let saveProficiencies = $state<string[]>([...(initSheet?.save_proficiencies ?? [])]);
  let skillProficiencies = $state<Record<string, number>>({
    ...(initSheet?.skill_proficiencies ?? {}),
  });

  let spellAbility = $state(initSheet?.spellcasting_ability ?? '');
  let pactMagic = $state(initSheet?.pact_magic ?? false);
  let spellSlots = $state<SpellSlotLevel[]>(
    (initSheet?.spell_slots ?? []).map((s) => ({ ...s }))
  );
  let spells = $state<SpellEntry[]>((initSheet?.spells ?? []).map((s) => ({ ...s })));

  let resources = $state<ClassResource[]>(
    (initSheet?.resources ?? []).map((r) => ({ ...r }))
  );
  let inventory = $state<InventoryItem[]>(
    (initSheet?.inventory ?? []).map((i) => ({ ...i }))
  );
  let currency = $state<Currency>({
    cp: initSheet?.currency?.cp ?? 0,
    sp: initSheet?.currency?.sp ?? 0,
    ep: initSheet?.currency?.ep ?? 0,
    gp: initSheet?.currency?.gp ?? 0,
    pp: initSheet?.currency?.pp ?? 0,
  });

  let armorType = $state(initSheet?.armor_type ?? 'custom');
  let armorBaseAc = $state(initSheet?.armor_base_ac ?? 10);
  let shieldEquipped = $state(initSheet?.shield_equipped ?? false);

  let deathSuccess = $state(initSheet?.death_saves_success ?? 0);
  let deathFail = $state(initSheet?.death_saves_fail ?? 0);
  let feats = $state<string[]>([...(initSheet?.feats ?? [])]);
  let useSpellPoints = $state(initSheet?.use_spell_points ?? false);
  let spellPointsCurrent = $state(initSheet?.spell_points_current ?? 0);
  let spellPointsMax = $state(initSheet?.spell_points_max ?? 0);

  let notes = $state(initSheet?.notes ?? '');
  let actions = $state<SheetAction[]>(
    initSheet?.actions ? initSheet.actions.map((a) => ({ ...a })) : []
  );
  let companions = $state<CompanionEntry[]>(
    initSheet?.companions ? initSheet.companions.map((c) => ({ ...c })) : []
  );

  // Inputs para agregar elementos
  let newActName = $state('');
  let newActFolder = $state('');
  let newActBonus = $state(5);
  let newActDamage = $state('1d8+3');
  let newActMulti = $state(0);
  let newActRecharge = $state('');

  let selectedBestiaryCompId = $state('');
  let newCompName = $state('');
  let newCompType = $state('Familiar / Bestia');
  let newCompHp = $state(7);
  let newCompAc = $state(12);
  let newCompSize = $state(1);
  let newCompNotes = $state('');

  let newResName = $state('');
  let newResMax = $state(2);
  let newResReset = $state('long');

  let presetSpellId = $state(STARTER_SPELLS_5E[0].id);
  let newSpellName = $state('');
  let newSpellLvl = $state(1);
  let newSpellDmg = $state('');
  let newSpellConc = $state(false);
  let newSlotLvl = $state(1);
  let newSlotTotal = $state(2);

  let newItemName = $state('');
  let newItemQty = $state(1);
  let newItemWeight = $state(1);

  let avatarFileEl = $state<HTMLInputElement | null>(null);

  function fmtMod(m: number): string {
    return m >= 0 ? `+${m}` : `${m}`;
  }

  function getAbilityScore(key: AbilityKey): number {
    if (key === 'STR') return str;
    if (key === 'DEX') return dex;
    if (key === 'CON') return con;
    if (key === 'INT') return intStat;
    if (key === 'WIS') return wis;
    return cha;
  }

  const passivePerception = $derived(
    10 + abilityMod(wis) + (skillProficiencies['perception'] ?? 0) * proficiency
  );

  const spellMod = $derived.by(() => {
    if (spellAbility === 'INT') return abilityMod(intStat);
    if (spellAbility === 'WIS') return abilityMod(wis);
    if (spellAbility === 'CHA') return abilityMod(cha);
    return 0;
  });

  const spellSaveDc = $derived(8 + proficiency + spellMod);
  const spellAttackBonus = $derived(proficiency + spellMod);

  const totalWeight = $derived(
    Math.round(
      inventory.reduce((sum, it) => sum + (it.weight || 0) * (it.quantity || 1), 0) * 10
    ) / 10
  );
  const maxCarryWeight = $derived(str * 15);
  const attunedCount = $derived(inventory.filter((i) => i.attuned).length);

  function buildSheetSnapshot(): CharacterSheet {
    const autoSub =
      race || className
        ? `${race} ${className} ${level}`.trim()
        : raceClass;
    return {
      race_class: autoSub,
      level: Math.max(1, Number(level) || 1),
      race,
      class_name: className,
      subclass,
      background,
      hit_die: Number(hitDie) || 8,
      hit_dice_used: Math.max(0, Number(hitDiceUsed) || 0),
      str: Number(str) || 10,
      dex: Number(dex) || 10,
      con: Number(con) || 10,
      int: Number(intStat) || 10,
      wis: Number(wis) || 10,
      cha: Number(cha) || 10,
      proficiency: Number(proficiency) || 2,
      speed: Number(speed) || 30,
      save_proficiencies: saveProficiencies,
      skill_proficiencies: skillProficiencies,
      spellcasting_ability: spellAbility,
      pact_magic: pactMagic,
      spell_slots: spellSlots,
      spells,
      resources,
      inventory,
      currency,
      armor_type: armorType,
      armor_base_ac: armorBaseAc,
      shield_equipped: shieldEquipped,
      death_saves_success: deathSuccess,
      death_saves_fail: deathFail,
      feats,
      use_spell_points: useSpellPoints,
      spell_points_current: spellPointsCurrent,
      spell_points_max: spellPointsMax,
      xp: Math.max(0, Number(xp) || 0),
      notes,
      actions,
      companions,
    };
  }

  function persistNow(closeAfter = false) {
    onSave({
      label: label.trim() || token.label,
      hp: Math.max(0, Math.min(maxHp, Number(hp) || 0)),
      max_hp: Math.max(1, Number(maxHp) || 1),
      temp_hp: Math.max(0, Number(tempHp) || 0),
      ac: Number(ac) || 10,
      vision_range: Math.max(1, Number(visionCells) || 5) * 50,
      avatar,
      conditions,
      sheet: buildSheetSnapshot(),
    });
    if (closeAfter) onClose();
  }

  function handleLevelUp() {
    if (level >= 20) return;
    const nextLvl = level + 1;
    const conMod = abilityMod(con);
    const hpGain = Math.max(1, Math.floor(hitDie / 2) + 1 + conMod);
    level = nextLvl;
    proficiency = proficiencyForLevel(nextLvl);
    maxHp = maxHp + hpGain;
    hp = hp + hpGain;
    onChatNotice(label, `⬆️ ¡Sube a Nivel ${nextLvl}! (+${hpGain} PG máx, competencia +${proficiency}).`);
    persistNow(false);
  }

  function printSheetPdf(compact = false) {
    const w = window.open('', '_blank', 'width=860,height=920');
    if (!w) return;
    try {
      w.opener = null;
    } catch {
      // Algunos navegadores bloquean reasignar opener
    }
    const modStr = (val: number) => {
      const m = abilityMod(val);
      return m >= 0 ? `+${m}` : `${m}`;
    };
    const skillsHtml = SKILLS_5E.map((sk) => {
      const prof = skillProficiencies[sk.id] ?? 0;
      const base =
        sk.ability === 'STR'
          ? str
          : sk.ability === 'DEX'
            ? dex
            : sk.ability === 'CON'
              ? con
              : sk.ability === 'INT'
                ? intStat
                : sk.ability === 'WIS'
                  ? wis
                  : cha;
      const total = abilityMod(base) + prof * proficiency;
      const mark = prof === 2 ? '★★' : prof === 1 ? '●' : '○';
      return `<li><span>${mark} ${escapeHtml(sk.name)} (${escapeHtml(sk.ability)})</span><strong>${escapeHtml(total >= 0 ? `+${total}` : total)}</strong></li>`;
    }).join('');
    const actionsHtml = actions
      .map(
        (a) =>
          `<li><strong>${escapeHtml(a.name)}</strong>: ${escapeHtml(a.attack_bonus >= 0 ? `+${a.attack_bonus}` : a.attack_bonus)} al impacto · ${escapeHtml(a.damage_formula)}</li>`
      )
      .join('');
    const spellsHtml = spells
      .map(
        (s) =>
          `<li><strong>Nv ${escapeHtml(s.level)} · ${escapeHtml(s.name)}</strong>${s.concentration ? ' (Conc.)' : ''}: ${escapeHtml(s.description || s.damage_formula)}</li>`
      )
      .join('');
    const itemsHtml = inventory
      .map(
        (i) =>
          `<li>${escapeHtml(i.name)} ×${escapeHtml(i.quantity)} (${escapeHtml(i.weight)} lb)</li>`
      )
      .join('');
    const featsPrefix = feats.length ? `Dotes: ${feats.map((f) => escapeHtml(f)).join(', ')}\n\n` : '';
    const notesContent = escapeHtml(notes || '—');
    const safeHtml = `<!DOCTYPE html><html lang="es"><head><meta charset="utf-8"><title>${escapeHtml(label)} - Hoja D&amp;D 5e</title>
<style>
  body { font-family: system-ui, -apple-system, sans-serif; color: #0f172a; padding: ${compact ? '12px' : '24px'}; max-width: ${compact ? '960px' : '800px'}; margin: 0 auto; font-size: ${compact ? '11px' : '13px'}; }
  h1 { margin: 0; font-size: ${compact ? '18px' : '24px'}; }
  .sub { color: #475569; margin: 4px 0 ${compact ? '8px' : '14px'}; font-size: ${compact ? '11px' : '13px'}; }
  .grid6 { display: grid; grid-template-columns: repeat(6, 1fr); gap: ${compact ? '4px' : '8px'}; margin-bottom: ${compact ? '8px' : '14px'}; }
  .box { border: 1px solid #cbd5e1; border-radius: 6px; padding: ${compact ? '4px' : '8px'}; text-align: center; }
  .box small { display: block; color: #64748b; font-size: ${compact ? '9px' : '10px'}; text-transform: uppercase; }
  .box strong { font-size: ${compact ? '14px' : '18px'}; display: block; }
  .cols { display: grid; grid-template-columns: ${compact ? '1fr 1fr 1fr' : '1fr 1.2fr'}; gap: ${compact ? '10px' : '16px'}; }
  h2 { font-size: 14px; border-bottom: 1px solid #cbd5e1; padding-bottom: 4px; margin: 14px 0 6px; text-transform: uppercase; }
  ul { list-style: none; padding: 0; margin: 0; font-size: 12px; }
  li { display: flex; justify-content: space-between; padding: 2px 0; border-bottom: 1px dotted #e2e8f0; }
  .notes { white-space: pre-wrap; font-size: 12px; background: #f8fafc; padding: 10px; border: 1px solid #e2e8f0; border-radius: 6px; }
</style></head><body>
<h1>${escapeHtml(label)}</h1>
<div class="sub">${escapeHtml(race)} · ${escapeHtml(className)} ${subclass ? `(${escapeHtml(subclass)})` : ''} · Nivel ${escapeHtml(level)} · PX ${escapeHtml(xp)} · Trasfondo: ${escapeHtml(background || '—')}</div>
<div class="grid6">
  <div class="box"><small>PG / Temp</small><strong>${escapeHtml(hp)}/${escapeHtml(maxHp)} (+${escapeHtml(tempHp)})</strong></div>
  <div class="box"><small>CA</small><strong>${escapeHtml(ac)}</strong></div>
  <div class="box"><small>Competencia</small><strong>+${escapeHtml(proficiency)}</strong></div>
  <div class="box"><small>Velocidad</small><strong>${escapeHtml(speed)} ft</strong></div>
  <div class="box"><small>Iniciativa</small><strong>${escapeHtml(modStr(dex))}</strong></div>
  <div class="box"><small>Dado Golpe</small><strong>d${escapeHtml(hitDie)}</strong></div>
</div>
<div class="grid6">
  <div class="box"><small>FUE</small><strong>${escapeHtml(str)} (${escapeHtml(modStr(str))})</strong></div>
  <div class="box"><small>DES</small><strong>${escapeHtml(dex)} (${escapeHtml(modStr(dex))})</strong></div>
  <div class="box"><small>CON</small><strong>${escapeHtml(con)} (${escapeHtml(modStr(con))})</strong></div>
  <div class="box"><small>INT</small><strong>${escapeHtml(intStat)} (${escapeHtml(modStr(intStat))})</strong></div>
  <div class="box"><small>SAB</small><strong>${escapeHtml(wis)} (${escapeHtml(modStr(wis))})</strong></div>
  <div class="box"><small>CAR</small><strong>${escapeHtml(cha)} (${escapeHtml(modStr(cha))})</strong></div>
</div>
<div class="cols">
  <div><h2>Habilidades</h2><ul>${skillsHtml}</ul></div>
  <div>
    <h2>Ataques y Acciones</h2><ul>${actionsHtml || '<li>Sin acciones</li>'}</ul>
    <h2>Conjuros</h2><ul>${spellsHtml || '<li>Sin conjuros</li>'}</ul>
    <h2>Equipo y Monedas (${escapeHtml(currency.gp)} PO)</h2><ul>${itemsHtml || '<li>Sin equipo</li>'}</ul>
  </div>
</div>
<h2>Rasgos, Dotes y Notas</h2>
<div class="notes">${featsPrefix}${notesContent}</div>
</body></html>`;
    w.document.open();
    w.document.write(safeHtml);
    w.document.close();
    setTimeout(() => w.print(), 250);
  }

  function toggleSaveProf(ab: AbilityKey) {
    if (saveProficiencies.includes(ab)) {
      saveProficiencies = saveProficiencies.filter((x) => x !== ab);
    } else {
      saveProficiencies = [...saveProficiencies, ab];
    }
  }

  function cycleSkillProf(skId: string) {
    const curr = skillProficiencies[skId] ?? 0;
    const next = (curr + 1) % 3;
    const copy = { ...skillProficiencies };
    if (next === 0) delete copy[skId];
    else copy[skId] = next;
    skillProficiencies = copy;
  }

  function rollStat(statName: string, score: number) {
    const m = abilityMod(score);
    onRollFormula(`1d20${fmtMod(m)}`, `${label} (${statName})`);
  }

  function rollSave(ab: AbilityKey) {
    const isProf = saveProficiencies.includes(ab);
    const total = abilityMod(getAbilityScore(ab)) + (isProf ? proficiency : 0);
    onRollFormula(`1d20${fmtMod(total)}`, `${label} · Salvación ${ab}`);
  }

  function rollSkill(skName: string, ab: AbilityKey, skId: string) {
    const rank = skillProficiencies[skId] ?? 0;
    const total = abilityMod(getAbilityScore(ab)) + rank * proficiency;
    onRollFormula(`1d20${fmtMod(total)}`, `${label} · ${skName}`);
  }

  function handleShortRest() {
    const availHd = Math.max(0, level - hitDiceUsed);
    let healed = 0;
    if (availHd > 0 && hp < maxHp) {
      const dRoll = Math.floor(Math.random() * hitDie) + 1;
      healed = Math.max(1, dRoll + abilityMod(con));
      hp = Math.min(maxHp, hp + healed);
      hitDiceUsed += 1;
    }
    resources = resources.map((r) =>
      r.reset_on === 'short' ? { ...r, current: r.max } : r
    );
    if (pactMagic) {
      spellSlots = spellSlots.map((s) => ({ ...s, used: 0 }));
    }
    onChatNotice(
      label,
      `⛺ Descanso Corto completado${healed > 0 ? ` (+${healed} HP usando 1d${hitDie})` : ''}. Recursos cortos restaurados.`
    );
    persistNow(false);
  }

  function handleLongRest() {
    hp = maxHp;
    deathSuccess = 0;
    deathFail = 0;
    const recoveredHd = Math.max(1, Math.floor(level / 2));
    hitDiceUsed = Math.max(0, hitDiceUsed - recoveredHd);
    resources = resources.map((r) => ({ ...r, current: r.max }));
    spellSlots = spellSlots.map((s) => ({ ...s, used: 0 }));
    spellPointsCurrent = spellPointsMax;
    onChatNotice(
      label,
      `🌙 Descanso Largo completado: HP al máximo (${maxHp}), espacios de conjuro y recursos restaurados.`
    );
    persistNow(false);
  }

  function rollDeathSave() {
    const d20 = Math.floor(Math.random() * 20) + 1;
    if (d20 === 20) {
      hp = 1;
      deathSuccess = 0;
      deathFail = 0;
      onChatNotice(label, `🎲 Salvación de Muerte: ¡20 NATURAL! Recupera 1 HP y vuelve en sí.`);
    } else if (d20 === 1) {
      deathFail = Math.min(3, deathFail + 2);
      onChatNotice(label, `🎲 Salvación de Muerte: ¡1 NATURAL! Suma 2 fallos (${deathFail}/3).`);
    } else if (d20 >= 10) {
      deathSuccess = Math.min(3, deathSuccess + 1);
      onChatNotice(label, `🎲 Salvación de Muerte: ${d20} — Éxito (${deathSuccess}/3).`);
    } else {
      deathFail = Math.min(3, deathFail + 1);
      onChatNotice(label, `🎲 Salvación de Muerte: ${d20} — Fallo (${deathFail}/3).`);
    }
    persistNow(false);
  }

  function castSpell(sp: SpellEntry) {
    if (sp.level > 0) {
      if (useSpellPoints) {
        const cost = SPELL_POINT_COST[sp.level] ?? sp.level + 1;
        if (spellPointsCurrent < cost) {
          onChatNotice(
            label,
            `No quedan suficientes Puntos de Conjuro (necesita ${cost}, tenés ${spellPointsCurrent}).`
          );
          return;
        }
        spellPointsCurrent = spellPointsCurrent - cost;
      } else {
        const slotIdx = spellSlots.findIndex(
          (s) => s.level >= sp.level && s.used < s.total
        );
        if (slotIdx === -1) {
          onChatNotice(label, `No quedan espacios de conjuro de nivel ${sp.level} o superior.`);
          return;
        }
        spellSlots = spellSlots.map((s, idx) =>
          idx === slotIdx ? { ...s, used: s.used + 1 } : s
        );
      }
    }

    if (sp.concentration && !conditions.includes('Concentración')) {
      conditions = [...conditions, 'Concentración'];
    }

    const concNote = sp.concentration ? ' [Activa Concentración]' : '';
    const saveNote =
      sp.save_ability && sp.save_ability !== 'ATAQUE'
        ? ` (Salvación ${sp.save_ability} CD ${spellSaveDc})`
        : '';

    onChatNotice(label, `✨ Lanza ${sp.name}${saveNote}${concNote}`);

    if (sp.save_ability === 'ATAQUE') {
      onRollFormula(
        `1d20${fmtMod(spellAttackBonus)}`,
        `${label} · ${sp.name} (Ataque Mágico)`
      );
    }
    if (sp.damage_formula.trim()) {
      onRollFormula(sp.damage_formula.trim(), `${label} · ${sp.name} (Efecto)`);
    }
    persistNow(false);
  }

  function addAction() {
    if (!newActName.trim()) return;
    actions = [
      ...actions,
      {
        id: crypto.randomUUID(),
        name: newActName.trim(),
        attack_bonus: Number(newActBonus) || 0,
        damage_formula: newActDamage.trim() || '1d6',
        multiattack_reps: Number(newActMulti) || 0,
        recharge: newActRecharge || null,
        recharged: true,
        folder: newActFolder.trim(),
      },
    ];
    newActName = '';
    newActMulti = 0;
    newActRecharge = '';
  }

  function addCustomCompanion() {
    if (!newCompName.trim()) return;
    const mhp = Math.max(1, Number(newCompHp) || 7);
    companions = [
      ...companions,
      {
        id: crypto.randomUUID(),
        name: newCompName.trim(),
        creature_type: newCompType.trim() || 'Compañero',
        hp: mhp,
        max_hp: mhp,
        ac: Math.max(1, Number(newCompAc) || 12),
        size: Math.max(1, Number(newCompSize) || 1),
        color: '#22c55e',
        avatar: null,
        notes: newCompNotes.trim(),
      },
    ];
    newCompName = '';
    newCompNotes = '';
  }

  function importBestiaryCompanion() {
    const m = bestiary.find((b) => b.id === selectedBestiaryCompId);
    if (!m) return;
    companions = [
      ...companions,
      {
        id: crypto.randomUUID(),
        name: m.name,
        creature_type: `${m.creature_type} (VD ${m.cr})`,
        hp: m.hp_avg,
        max_hp: m.hp_avg,
        ac: m.ac,
        size: m.size,
        color: m.color || '#22c55e',
        avatar: m.avatar,
        notes: '',
      },
    ];
    selectedBestiaryCompId = '';
  }

  function addResource() {
    if (!newResName.trim()) return;
    const m = Math.max(1, Number(newResMax) || 1);
    resources = [
      ...resources,
      {
        id: crypto.randomUUID(),
        name: newResName.trim(),
        current: m,
        max: m,
        reset_on: newResReset,
      },
    ];
    newResName = '';
  }

  function addPresetSpell() {
    const found = STARTER_SPELLS_5E.find((s) => s.id === presetSpellId);
    if (!found) return;
    spells = [...spells, { ...found, id: crypto.randomUUID() }];
  }

  function addCustomSpell() {
    if (!newSpellName.trim()) return;
    spells = [
      ...spells,
      {
        id: crypto.randomUUID(),
        name: newSpellName.trim(),
        level: Math.max(0, Math.min(9, Number(newSpellLvl) || 0)),
        school: 'Universal',
        concentration: newSpellConc,
        damage_formula: newSpellDmg.trim(),
        save_ability: '',
        description: '',
      },
    ];
    newSpellName = '';
    newSpellDmg = '';
    newSpellConc = false;
  }

  function upsertSlotLevel() {
    const lvl = Math.max(1, Math.min(9, Number(newSlotLvl) || 1));
    const tot = Math.max(0, Number(newSlotTotal) || 0);
    const exists = spellSlots.some((s) => s.level === lvl);
    if (tot === 0) {
      spellSlots = spellSlots.filter((s) => s.level !== lvl);
    } else if (exists) {
      spellSlots = spellSlots.map((s) =>
        s.level === lvl ? { ...s, total: tot, used: Math.min(s.used, tot) } : s
      );
    } else {
      spellSlots = [...spellSlots, { level: lvl, total: tot, used: 0 }].sort(
        (a, b) => a.level - b.level
      );
    }
  }

  function addItem() {
    if (!newItemName.trim()) return;
    inventory = [
      ...inventory,
      {
        id: crypto.randomUUID(),
        name: newItemName.trim(),
        quantity: Math.max(1, Number(newItemQty) || 1),
        weight: Math.max(0, Number(newItemWeight) || 0),
        equipped: false,
        attuned: false,
      },
    ];
    newItemName = '';
    newItemQty = 1;
    newItemWeight = 1;
  }

  function recalculateAcFromArmor(presetId: string) {
    const preset = ARMORS_5E.find((a) => a.id === presetId);
    if (!preset) return;
    armorType = preset.armorType;
    armorBaseAc = preset.baseAc;
    ac = computeArmorClass(
      preset.armorType,
      preset.baseAc,
      shieldEquipped,
      dex,
      con,
      wis
    );
  }

  function rollAction(act: SheetAction) {
    const atkFormula =
      act.attack_bonus >= 0 ? `1d20+${act.attack_bonus}` : `1d20${act.attack_bonus}`;
    onRollFormula(atkFormula, `${label} · ${act.name} (Ataque)`);
    if (act.damage_formula.trim()) {
      onRollFormula(act.damage_formula.trim(), `${label} · ${act.name} (Daño)`);
    }
  }

  function handleAvatarUpload(e: Event) {
    const input = e.target as HTMLInputElement;
    const file = input.files?.[0];
    if (!file) return;

    const reader = new FileReader();
    reader.onload = () => {
      if (typeof reader.result !== 'string') return;
      const img = new Image();
      img.onload = () => {
        const MAX_DIM = 256;
        let { width, height } = img;
        if (width > MAX_DIM || height > MAX_DIM) {
          const ratio = Math.min(MAX_DIM / width, MAX_DIM / height);
          width = Math.round(width * ratio);
          height = Math.round(height * ratio);
        }
        const canvas = document.createElement('canvas');
        canvas.width = width;
        canvas.height = height;
        const ctx = canvas.getContext('2d');
        if (ctx) {
          ctx.drawImage(img, 0, 0, width, height);
          avatar = canvas.toDataURL('image/webp', 0.85);
        }
      };
      img.src = reader.result;
    };
    reader.readAsDataURL(file);
    input.value = '';
  }
</script>

<div class="modal-backdrop" role="presentation" onclick={onClose}>
  <div
    class="sheet-modal"
    role="dialog"
    aria-label={`Ficha de ${label}`}
    tabindex="-1"
    onclick={(e) => e.stopPropagation()}
    onkeydown={(e) => {
      if (e.key === 'Escape') onClose();
    }}
  >
    <header class="sheet-header">
      <div class="sheet-identity">
        <button
          class="avatar-btn"
          onclick={() => avatarFileEl?.click()}
          title="Cambiar imagen de ficha"
        >
          {#if sanitizeMediaUrl(avatar)}
            <img src={sanitizeMediaUrl(avatar)} alt={label} referrerpolicy="no-referrer" />
          {:else}
            <span class="avatar-placeholder" style:background={token.color}>
              {label.slice(0, 2).toUpperCase()}
            </span>
          {/if}
        </button>
        <input
          type="file"
          accept="image/*"
          class="hidden-file"
          bind:this={avatarFileEl}
          onchange={handleAvatarUpload}
        />

        <div class="title-inputs">
          <input type="text" class="name-input" bind:value={label} placeholder="Nombre" />
          <div class="meta-line">
            <input type="text" class="mini-in" bind:value={race} placeholder="Raza" />
            <input type="text" class="mini-in" bind:value={className} placeholder="Clase" />
            <label class="lvl-chip">
              Nv <input type="number" min="1" max="20" bind:value={level} />
            </label>
          </div>
        </div>
      </div>

      <div class="rest-buttons">
        <button class="rest-btn" onclick={() => printSheetPdf(false)} title="Imprimir o guardar hoja en PDF clásico">
          🖨️ PDF
        </button>
        <button class="rest-btn" onclick={() => printSheetPdf(true)} title="Hoja PDF compacta de 1 página">
          📄 Compacto
        </button>
        <button class="rest-btn" onclick={handleShortRest} title="Gastar Dado de Golpe y recargar recursos cortos">
          ⛺ Descanso Corto
        </button>
        <button class="rest-btn long" onclick={handleLongRest} title="Recuperar todo el HP, recursos y espacios de conjuro">
          🌙 Descanso Largo
        </button>
        <button class="close-btn" onclick={onClose} title="Cerrar">✕</button>
      </div>
    </header>

    <nav class="sheet-tabs">
      <button class:active={activeTab === 'main'} onclick={() => (activeTab = 'main')}>
        Principal y Habilidades
      </button>
      <button class:active={activeTab === 'actions'} onclick={() => (activeTab = 'actions')}>
        Ataques y Recursos ({actions.length})
      </button>
      <button class:active={activeTab === 'spells'} onclick={() => (activeTab = 'spells')}>
        Grimorio ({spells.length})
      </button>
      <button class:active={activeTab === 'inventory'} onclick={() => (activeTab = 'inventory')}>
        Inventario ({totalWeight}/{maxCarryWeight} lb)
      </button>
      <button class:active={activeTab === 'companions'} onclick={() => (activeTab = 'companions')}>
        Compañeros ({companions.length})
      </button>
    </nav>

    <div class="sheet-body">
      {#if activeTab === 'main'}
        <div class="vitals-grid">
          <label class="vital-box">
            <span>HP Actual</span>
            <input type="number" bind:value={hp} />
          </label>
          <label class="vital-box">
            <span>HP Máx</span>
            <input type="number" min="1" bind:value={maxHp} />
          </label>
          <label class="vital-box">
            <span>PG Temp</span>
            <input type="number" min="0" bind:value={tempHp} />
          </label>
          <label class="vital-box">
            <span>CA</span>
            <input type="number" bind:value={ac} />
          </label>
          <label class="vital-box">
            <span>Competencia</span>
            <input type="number" min="2" max="9" bind:value={proficiency} />
          </label>
          <label class="vital-box">
            <span>Velocidad</span>
            <input type="number" bind:value={speed} />
          </label>
          <div class="vital-box">
            <span>Iniciativa</span>
            <button
              class="init-roll-btn"
              onclick={() => onRollInitiative(token, abilityMod(dex))}
            >
              🎲 {fmtMod(abilityMod(dex))}
            </button>
          </div>
        </div>

        {#if hp <= 0}
          <div class="death-saves-bar">
            <div>
              <strong>Salvaciones de Muerte</strong>
              <span>Éxitos: {deathSuccess}/3 · Fallos: {deathFail}/3</span>
            </div>
            <button class="btn-death" onclick={rollDeathSave}>🎲 Tirar Salvación</button>
          </div>
        {/if}

        <div class="xp-bar-row">
          <div class="xp-info">
            <label>
              <span>PX Actuales:</span>
              <input type="number" class="w-xp" min="0" bind:value={xp} />
            </label>
            <span class="xp-target">/ {nextLevelXp(level)} PX para Nv {Math.min(20, level + 1)}</span>
          </div>
          <div class="xp-track">
            <div
              class="xp-fill"
              style:width={`${Math.min(100, Math.round((xp / Math.max(1, nextLevelXp(level))) * 100))}%`}
            ></div>
          </div>
          {#if level < 20 && xp >= nextLevelXp(level)}
            <button class="btn-lvl-up" onclick={handleLevelUp}>
              ⬆️ ¡Subir a Nivel {level + 1}!
            </button>
          {/if}
        </div>

        <div class="stats-grid">
          {#each [
            { key: 'STR' as AbilityKey, name: 'FUE', get: () => str, set: (v: number) => (str = v) },
            { key: 'DEX' as AbilityKey, name: 'DES', get: () => dex, set: (v: number) => (dex = v) },
            { key: 'CON' as AbilityKey, name: 'CON', get: () => con, set: (v: number) => (con = v) },
            { key: 'INT' as AbilityKey, name: 'INT', get: () => intStat, set: (v: number) => (intStat = v) },
            { key: 'WIS' as AbilityKey, name: 'SAB', get: () => wis, set: (v: number) => (wis = v) },
            { key: 'CHA' as AbilityKey, name: 'CAR', get: () => cha, set: (v: number) => (cha = v) },
          ] as stat}
            {@const isSaveProf = saveProficiencies.includes(stat.key)}
            {@const saveTotal = abilityMod(stat.get()) + (isSaveProf ? proficiency : 0)}
            <div class="stat-card">
              <span class="stat-name">{stat.name}</span>
              <button
                class="stat-mod"
                onclick={() => rollStat(stat.name, stat.get())}
                title={`Tirar prueba de ${stat.name}`}
              >
                {fmtMod(abilityMod(stat.get()))}
              </button>
              <input
                type="number"
                class="stat-val"
                value={stat.get()}
                onchange={(e) => stat.set(Number((e.target as HTMLInputElement).value) || 10)}
              />
              <div class="save-row">
                <button
                  class="prof-dot"
                  class:on={isSaveProf}
                  onclick={() => toggleSaveProf(stat.key)}
                  title="Competente en salvación"
                >
                  {isSaveProf ? '●' : '○'}
                </button>
                <button class="save-roll" onclick={() => rollSave(stat.key)}>
                  Salv {fmtMod(saveTotal)}
                </button>
              </div>
            </div>
          {/each}
        </div>

        <div class="section">
          <div class="section-header-row">
            <span class="section-title">18 Habilidades (Clic ● para competencia/pericia · Clic nombre para tirar)</span>
            <span class="passive-pill">Percepción Pasiva: <strong>{passivePerception}</strong></span>
          </div>
          <div class="skills-list-grid">
            {#each SKILLS_5E as sk (sk.id)}
              {@const rank = skillProficiencies[sk.id] ?? 0}
              {@const bonus = abilityMod(getAbilityScore(sk.ability)) + rank * proficiency}
              <div class="sk-item">
                <button
                  class="sk-rank"
                  class:prof={rank === 1}
                  class:exp={rank === 2}
                  onclick={() => cycleSkillProf(sk.id)}
                  title="Alternar Normal / Competente / Pericia"
                >
                  {rank === 2 ? '★' : rank === 1 ? '●' : '○'}
                </button>
                <button
                  class="sk-roll-btn"
                  onclick={() => rollSkill(sk.name, sk.ability, sk.id)}
                >
                  <span>{sk.name} <small>({sk.ability})</small></span>
                  <strong>{fmtMod(bonus)}</strong>
                </button>
              </div>
            {/each}
          </div>
        </div>
      {:else if activeTab === 'actions'}
        <!-- Recursos de clase -->
        <div class="section">
          <div class="section-header-row">
            <span class="section-title">Recursos de Clase y Dados de Golpe ({level - hitDiceUsed}/{level} d{hitDie})</span>
            <label class="vis-inline">
              Visión (casillas):
              <input type="number" min="1" max="30" class="w-xs" bind:value={visionCells} />
            </label>
          </div>
          <div class="resources-grid">
            {#each resources as res (res.id)}
              <div class="res-box">
                <div class="res-top">
                  <strong>{res.name}</strong>
                  <small>{res.reset_on === 'short' ? 'Corto' : 'Largo'}</small>
                </div>
                <div class="res-controls">
                  <button onclick={() => (res.current = Math.max(0, res.current - 1))}>-</button>
                  <span>{res.current} / {res.max}</span>
                  <button onclick={() => (res.current = Math.min(res.max, res.current + 1))}>+</button>
                  <button
                    class="del-mini"
                    onclick={() => (resources = resources.filter((x) => x.id !== res.id))}
                  >
                    ✕
                  </button>
                </div>
              </div>
            {/each}
          </div>
          <div class="add-row">
            <input type="text" placeholder="Nuevo recurso (ej. Furia, Ki)" bind:value={newResName} />
            <input type="number" class="w-sm" min="1" bind:value={newResMax} />
            <select class="w-md" bind:value={newResReset}>
              <option value="short">Descanso Corto</option>
              <option value="long">Descanso Largo</option>
            </select>
            <button class="btn-add" onclick={addResource}>+ Recurso</button>
          </div>
        </div>

        <!-- Acciones -->
        <div class="section">
          <div class="section-title">Ataques, Poderes y Multiataque</div>
          <div class="actions-list">
            {#each actions as act (act.id)}
              <div class="action-row">
                <button class="action-roll" onclick={() => rollAction(act)}>
                  <strong>{act.name}</strong>
                  <span>
                    {#if act.folder?.trim()}[{act.folder.trim()}] · {/if}
                    {fmtMod(act.attack_bonus)} · {act.damage_formula}
                    {#if (act.multiattack_reps ?? 0) > 0}· Multi ×{act.multiattack_reps}{/if}
                    {#if act.recharge}· Recarga {act.recharge}{/if}
                  </span>
                </button>
                <button
                  class="action-del"
                  onclick={() => (actions = actions.filter((a) => a.id !== act.id))}
                >
                  ✕
                </button>
              </div>
            {/each}
          </div>

          <div class="add-row">
            <input type="text" placeholder="Ataque (ej. Espada Larga)" bind:value={newActName} />
            <input type="text" class="w-md" placeholder="Carpeta (opc.)" bind:value={newActFolder} />
            <input type="number" class="w-sm" bind:value={newActBonus} title="Bono ataque" />
            <input type="text" class="w-md" placeholder="1d8+3" bind:value={newActDamage} />
            <select class="w-md" bind:value={newActMulti}>
              <option value={0}>Sin Multi</option>
              <option value={1}>Multi ×1</option>
              <option value={2}>Multi ×2</option>
              <option value={3}>Multi ×3</option>
            </select>
            <button class="btn-add" onclick={addAction}>+ Añadir</button>
          </div>
        </div>
      {:else if activeTab === 'spells'}
        <div class="spell-header-bar">
          <label class="field-inline">
            <span>Atributo Mágico</span>
            <select bind:value={spellAbility}>
              <option value="">Ninguno</option>
              <option value="INT">INT</option>
              <option value="WIS">SAB</option>
              <option value="CHA">CAR</option>
            </select>
          </label>
          <label class="field-inline">
            <input type="checkbox" bind:checked={pactMagic} />
            <span>Magia del Pacto (Brujo)</span>
          </label>
          <label class="field-inline">
            <input type="checkbox" bind:checked={useSpellPoints} />
            <span>Puntos de Conjuro (DMG)</span>
          </label>
          {#if spellAbility}
            <div class="spell-dc-chips">
              <span>CD Salvación: <strong>{spellSaveDc}</strong></span>
              <span>Ataque Mágico: <strong>{fmtMod(spellAttackBonus)}</strong></span>
            </div>
          {/if}
        </div>

        {#if useSpellPoints}
          <div class="section">
            <div class="section-title">Puntos de Conjuro (Pool DMG)</div>
            <div class="add-row">
              <span>Actuales:</span>
              <input type="number" class="w-sm" min="0" bind:value={spellPointsCurrent} />
              <span>/ Máx:</span>
              <input type="number" class="w-sm" min="0" bind:value={spellPointsMax} />
              <button
                type="button"
                class="btn-sm"
                onclick={() => (spellPointsCurrent = spellPointsMax)}
              >
                Restaurar
              </button>
            </div>
          </div>
        {:else}

        <div class="section">
          <div class="section-title">Espacios de Conjuro (Spell Slots)</div>
          <div class="slots-grid">
            {#each spellSlots as sl (sl.level)}
              <div class="slot-card">
                <div class="slot-top">
                  <strong>Nivel {sl.level}</strong>
                  <span>{sl.total - sl.used}/{sl.total}</span>
                </div>
                <div class="slot-dots">
                  {#each Array.from({ length: sl.total }) as _, idx}
                    <button
                      class="slot-pip"
                      class:available={idx >= sl.used}
                      onclick={() => {
                        sl.used = idx < sl.used ? idx : idx + 1;
                      }}
                      title="Clic para gastar o recuperar espacio"
                    ></button>
                  {/each}
                </div>
              </div>
            {/each}
          </div>
          <div class="add-row">
            <input type="number" class="w-sm" min="1" max="9" bind:value={newSlotLvl} title="Nivel de espacio" />
            <input type="number" class="w-sm" min="0" max="6" bind:value={newSlotTotal} title="Cantidad total (0 borra)" />
            <button class="btn-add" onclick={upsertSlotLevel}>Ajustar Nivel de Espacio</button>
          </div>
        </div>
        {/if}

        <div class="section">
          <div class="section-title">Conjuros Preparados / Conocidos</div>
          <div class="actions-list">
            {#each spells as sp (sp.id)}
              <div class="action-row">
                <button class="action-roll spell" onclick={() => castSpell(sp)}>
                  <div>
                    <strong>✨ {sp.name}</strong>
                    <small class="sp-lvl">{sp.level === 0 ? 'Truco' : `Nv ${sp.level}`}</small>
                    {#if sp.concentration}
                      <small class="conc-badge">Concentración</small>
                    {/if}
                  </div>
                  <span>{sp.damage_formula || sp.school}</span>
                </button>
                <button
                  class="action-del"
                  onclick={() => (spells = spells.filter((x) => x.id !== sp.id))}
                >
                  ✕
                </button>
              </div>
            {/each}
          </div>

          <div class="add-row">
            <select bind:value={presetSpellId}>
              {#each STARTER_SPELLS_5E as p (p.id)}
                <option value={p.id}>
                  {p.name} ({p.level === 0 ? 'Truco' : `Nv ${p.level}`}{p.concentration ? ' · Conc.' : ''})
                </option>
              {/each}
            </select>
            <button class="btn-add" onclick={addPresetSpell}>+ Del Compendio</button>
          </div>

          <div class="add-row">
            <input type="text" placeholder="Conjuro personalizado" bind:value={newSpellName} />
            <input type="number" class="w-sm" min="0" max="9" bind:value={newSpellLvl} title="Nivel (0=Truco)" />
            <input type="text" class="w-md" placeholder="Daño (ej. 3d6)" bind:value={newSpellDmg} />
            <label class="field-inline">
              <input type="checkbox" bind:checked={newSpellConc} />
              <span>Conc.</span>
            </label>
            <button class="btn-add" onclick={addCustomSpell}>+ Crear</button>
          </div>
        </div>
      {:else if activeTab === 'inventory'}
        <div class="section">
          <div class="section-title">Monedero</div>
          <div class="coins-row">
            <label><span>PC</span><input type="number" bind:value={currency.cp} /></label>
            <label><span>PP</span><input type="number" bind:value={currency.sp} /></label>
            <label><span>PE</span><input type="number" bind:value={currency.ep} /></label>
            <label><span>PO</span><input type="number" bind:value={currency.gp} /></label>
            <label><span>PPT</span><input type="number" bind:value={currency.pp} /></label>
          </div>
        </div>

        <div class="section">
          <div class="section-header-row">
            <span class="section-title">Cálculo rápido de Armadura</span>
            <label class="field-inline">
              <input
                type="checkbox"
                bind:checked={shieldEquipped}
                onchange={() => {
                  if (armorType !== 'custom') {
                    ac = computeArmorClass(armorType, armorBaseAc, shieldEquipped, dex, con, wis);
                  }
                }}
              />
              <span>Escudo (+2 CA)</span>
            </label>
          </div>
          <select
            onchange={(e) => recalculateAcFromArmor((e.target as HTMLSelectElement).value)}
          >
            <option value="">-- Elegir plantilla para recalcular CA ({ac}) --</option>
            {#each ARMORS_5E as arm (arm.id)}
              <option value={arm.id}>{arm.name}</option>
            {/each}
          </select>
        </div>

        <div class="section">
          <div class="section-header-row">
            <span class="section-title">
              Equipo y Mochila — Peso:
              <strong class:overweight={totalWeight > maxCarryWeight}>
                {totalWeight} / {maxCarryWeight} lb
              </strong>
              {totalWeight > maxCarryWeight ? ' (¡Sobrecargado!)' : ''}
            </span>
            <span class="passive-pill">Sintonizados: {attunedCount}/3</span>
          </div>

          <div class="actions-list">
            {#each inventory as item (item.id)}
              <div class="inv-row">
                <span class="inv-name">
                  <strong>{item.name}</strong> (×{item.quantity} · {item.weight} lb)
                </span>
                <label class="field-inline">
                  <input type="checkbox" bind:checked={item.equipped} />
                  <span>Equip.</span>
                </label>
                <label class="field-inline">
                  <input
                    type="checkbox"
                    checked={item.attuned}
                    disabled={!item.attuned && attunedCount >= 3}
                    onchange={(e) => (item.attuned = (e.target as HTMLInputElement).checked)}
                  />
                  <span>Sint.</span>
                </label>
                <button
                  class="action-del"
                  onclick={() => (inventory = inventory.filter((x) => x.id !== item.id))}
                >
                  ✕
                </button>
              </div>
            {/each}
          </div>

          <div class="add-row">
            <input type="text" placeholder="Objeto (ej. Poción de Curación)" bind:value={newItemName} />
            <input type="number" class="w-sm" min="1" bind:value={newItemQty} title="Cantidad" />
            <input type="number" class="w-sm" step="0.5" min="0" bind:value={newItemWeight} title="Peso unitario (lb)" />
            <button class="btn-add" onclick={addItem}>+ Objeto</button>
          </div>
        </div>

        <div class="section">
          <div class="section-title">Rasgos, Historia y Notas</div>
          <textarea rows="3" bind:value={notes} placeholder="Rasgos, dotes, notas de campaña..."></textarea>
        </div>
      {:else if activeTab === 'companions'}
        <div class="section">
          <div class="section-title">Compañeros, Familiares e Invocaciones ({companions.length})</div>
          {#if bestiary.length > 0}
            <div class="add-row">
              <select bind:value={selectedBestiaryCompId}>
                <option value="">Importar criatura del Bestiario...</option>
                {#each bestiary as m (m.id)}
                  <option value={m.id}>{m.name} (VD {m.cr} · PG {m.hp_avg})</option>
                {/each}
              </select>
              <button class="btn-add" onclick={importBestiaryCompanion} disabled={!selectedBestiaryCompId}>
                + Importar
              </button>
            </div>
          {/if}

          <div class="actions-list">
            {#each companions as comp (comp.id)}
              <div class="action-row">
                <div class="action-roll">
                  <strong>🐾 {comp.name}</strong>
                  <span>
                    {comp.creature_type || 'Compañero'} · PG {comp.hp}/{comp.max_hp} · CA {comp.ac} · {comp.size}×{comp.size}
                    {#if comp.notes} · {comp.notes}{/if}
                  </span>
                </div>
                {#if onSpawnCompanion}
                  <button
                    type="button"
                    class="btn-add"
                    onclick={() => {
                      persistNow(false);
                      onSpawnCompanion?.(comp);
                    }}
                    title="Colocar este compañero en el mapa junto al personaje"
                  >
                    📍 Desplegar
                  </button>
                {/if}
                <button
                  type="button"
                  class="action-del"
                  onclick={() => (companions = companions.filter((c) => c.id !== comp.id))}
                >
                  ✕
                </button>
              </div>
            {/each}
          </div>

          <div class="add-row">
            <input type="text" placeholder="Nombre (ej. Lobo, Búho)" bind:value={newCompName} />
            <input type="text" class="w-md" placeholder="Tipo (ej. Bestia)" bind:value={newCompType} />
            <input type="number" class="w-sm" min="1" bind:value={newCompHp} title="PG Máx" />
            <input type="number" class="w-sm" min="1" bind:value={newCompAc} title="CA" />
            <select class="w-sm" bind:value={newCompSize} title="Tamaño">
              <option value={1}>1×1</option>
              <option value={2}>2×2</option>
            </select>
            <button type="button" class="btn-add" onclick={addCustomCompanion}>+ Añadir</button>
          </div>
          <input type="text" placeholder="Notas del compañero (sentidos, orden, duración...)" bind:value={newCompNotes} />
        </div>
      {/if}
    </div>

    <footer class="sheet-footer">
      <button class="btn-cancel" onclick={onClose}>Cerrar</button>
      <button class="btn-save" onclick={() => persistNow(true)}>Guardar Ficha</button>
    </footer>
  </div>
</div>

<style>
  .modal-backdrop {
    position: fixed;
    inset: 0;
    background: rgba(2, 6, 23, 0.76);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 105;
    padding: 1rem;
  }

  .sheet-modal {
    background: #0f172a;
    border: 1px solid #334155;
    border-radius: 12px;
    width: 100%;
    max-width: 740px;
    height: 88vh;
    display: flex;
    flex-direction: column;
    box-shadow: 0 24px 55px rgba(0, 0, 0, 0.8);
    overflow: hidden;
  }

  .sheet-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 0.75rem 1rem;
    background: #0b1120;
    border-bottom: 1px solid #1e293b;
    gap: 0.75rem;
    flex-wrap: wrap;
  }

  .sheet-identity {
    display: flex;
    align-items: center;
    gap: 0.7rem;
    flex: 1;
  }

  .avatar-btn {
    width: 50px;
    height: 50px;
    border-radius: 50%;
    padding: 0;
    border: 2px solid #475569;
    overflow: hidden;
    cursor: pointer;
    background: #1e293b;
    flex-shrink: 0;
  }
  .avatar-btn img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .avatar-placeholder {
    width: 100%;
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    font-weight: 700;
    color: white;
  }

  .hidden-file {
    display: none;
  }

  .title-inputs {
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
    flex: 1;
  }

  .name-input {
    font-size: 0.98rem !important;
    font-weight: 700;
    padding: 0.2rem 0.4rem !important;
  }

  .meta-line {
    display: flex;
    gap: 0.35rem;
    align-items: center;
  }
  .mini-in {
    padding: 0.18rem 0.4rem !important;
    font-size: 0.75rem !important;
  }
  .lvl-chip {
    display: flex;
    align-items: center;
    gap: 0.25rem;
    font-size: 0.75rem;
    color: #94a3b8;
    white-space: nowrap;
  }
  .lvl-chip input {
    width: 50px !important;
    padding: 0.18rem !important;
    text-align: center;
  }

  .rest-buttons {
    display: flex;
    align-items: center;
    gap: 0.4rem;
  }
  .rest-btn {
    background: #1e293b;
    border: 1px solid #334155;
    color: #e2e8f0;
    border-radius: 6px;
    padding: 0.34rem 0.6rem;
    font-size: 0.75rem;
    font-weight: 600;
    cursor: pointer;
  }
  .rest-btn.long {
    background: #1e1b4b;
    border-color: #6366f1;
    color: #c7d2fe;
  }

  .close-btn {
    background: transparent;
    border: none;
    color: #94a3b8;
    font-size: 1.15rem;
    cursor: pointer;
    padding: 0.2rem 0.4rem;
  }

  .sheet-tabs {
    display: flex;
    background: #0b1120;
    border-bottom: 1px solid #1e293b;
  }
  .sheet-tabs button {
    flex: 1;
    background: transparent;
    border: none;
    border-bottom: 2px solid transparent;
    color: #94a3b8;
    padding: 0.55rem 0.4rem;
    font-size: 0.78rem;
    font-weight: 600;
    cursor: pointer;
  }
  .sheet-tabs button.active {
    color: #f8fafc;
    border-bottom-color: #3b82f6;
    background: #111c33;
  }

  .sheet-body {
    flex: 1;
    padding: 0.9rem 1rem;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 0.9rem;
  }

  .vitals-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(90px, 1fr));
    gap: 0.45rem;
  }

  .vital-box {
    background: #1e293b;
    border: 1px solid #334155;
    border-radius: 8px;
    padding: 0.4rem;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 0.2rem;
  }
  .vital-box span {
    font-size: 0.66rem;
    color: #94a3b8;
    text-transform: uppercase;
  }
  .vital-box input {
    text-align: center;
    font-weight: 700;
    padding: 0.18rem !important;
  }

  .init-roll-btn {
    background: #2563eb;
    color: white;
    border: none;
    border-radius: 5px;
    padding: 0.22rem 0.45rem;
    font-size: 0.78rem;
    font-weight: 700;
    cursor: pointer;
    width: 100%;
  }

  .death-saves-bar {
    display: flex;
    justify-content: space-between;
    align-items: center;
    background: rgba(127, 29, 29, 0.35);
    border: 1px solid #ef4444;
    border-radius: 8px;
    padding: 0.5rem 0.8rem;
    font-size: 0.8rem;
  }
  .death-saves-bar span {
    color: #fca5a5;
    margin-left: 0.6rem;
  }
  .btn-death {
    background: #dc2626;
    color: white;
    border: none;
    border-radius: 6px;
    padding: 0.35rem 0.75rem;
    font-weight: 700;
    cursor: pointer;
  }

  .stats-grid {
    display: grid;
    grid-template-columns: repeat(6, 1fr);
    gap: 0.45rem;
  }

  .stat-card {
    background: #1e293b;
    border: 1px solid #334155;
    border-radius: 8px;
    padding: 0.45rem 0.3rem;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 0.25rem;
  }
  .stat-name {
    font-size: 0.7rem;
    font-weight: 700;
    color: #94a3b8;
  }
  .stat-mod {
    background: #0f172a;
    border: 1px solid #3b82f6;
    color: #38bdf8;
    border-radius: 6px;
    padding: 0.2rem 0.55rem;
    font-size: 0.9rem;
    font-weight: 700;
    cursor: pointer;
  }
  .stat-val {
    width: 48px !important;
    text-align: center;
    padding: 0.15rem !important;
    font-size: 0.76rem !important;
  }
  .save-row {
    display: flex;
    align-items: center;
    gap: 0.2rem;
    width: 100%;
    justify-content: center;
  }
  .prof-dot {
    background: transparent;
    border: none;
    color: #64748b;
    cursor: pointer;
    padding: 0;
    font-size: 0.75rem;
  }
  .prof-dot.on {
    color: #22c55e;
  }
  .save-roll {
    background: transparent;
    border: none;
    color: #cbd5e1;
    font-size: 0.68rem;
    cursor: pointer;
    padding: 0.1rem;
  }
  .save-roll:hover {
    color: #38bdf8;
  }

  .section {
    display: flex;
    flex-direction: column;
    gap: 0.45rem;
  }
  .section-header-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 0.5rem;
    flex-wrap: wrap;
  }
  .section-title {
    font-size: 0.74rem;
    text-transform: uppercase;
    color: #94a3b8;
    font-weight: 700;
  }
  .passive-pill {
    font-size: 0.74rem;
    background: #1e293b;
    border: 1px solid #334155;
    padding: 0.15rem 0.5rem;
    border-radius: 5px;
    color: #cbd5e1;
  }

  .skills-list-grid {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 0.35rem;
  }
  .sk-item {
    display: flex;
    align-items: center;
    background: #1e293b;
    border: 1px solid #334155;
    border-radius: 6px;
    padding: 0.2rem 0.35rem;
    gap: 0.25rem;
  }
  .sk-rank {
    background: transparent;
    border: none;
    color: #64748b;
    cursor: pointer;
    font-size: 0.78rem;
    padding: 0.1rem 0.2rem;
  }
  .sk-rank.prof {
    color: #22c55e;
  }
  .sk-rank.exp {
    color: #eab308;
  }
  .sk-roll-btn {
    flex: 1;
    display: flex;
    justify-content: space-between;
    background: transparent;
    border: none;
    color: #e2e8f0;
    font-size: 0.75rem;
    cursor: pointer;
    padding: 0.15rem;
  }
  .sk-roll-btn:hover {
    color: #38bdf8;
  }
  .sk-roll-btn small {
    color: #94a3b8;
  }

  .resources-grid,
  .slots-grid {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 0.45rem;
  }

  .res-box,
  .slot-card {
    background: #1e293b;
    border: 1px solid #334155;
    border-radius: 8px;
    padding: 0.45rem 0.6rem;
    display: flex;
    flex-direction: column;
    gap: 0.35rem;
  }
  .res-top,
  .slot-top {
    display: flex;
    justify-content: space-between;
    font-size: 0.76rem;
  }
  .res-top small {
    color: #94a3b8;
  }
  .res-controls {
    display: flex;
    align-items: center;
    gap: 0.35rem;
    font-size: 0.8rem;
  }
  .res-controls button {
    background: #0f172a;
    color: white;
    border: 1px solid #334155;
    border-radius: 4px;
    padding: 0.15rem 0.45rem;
    cursor: pointer;
  }
  .del-mini {
    margin-left: auto;
    color: #fca5a5 !important;
  }

  .slot-dots {
    display: flex;
    gap: 0.3rem;
    flex-wrap: wrap;
  }
  .slot-pip {
    width: 16px;
    height: 16px;
    border-radius: 50%;
    border: 2px solid #38bdf8;
    background: transparent;
    cursor: pointer;
    padding: 0;
  }
  .slot-pip.available {
    background: #38bdf8;
  }

  .spell-header-bar {
    display: flex;
    align-items: center;
    gap: 0.85rem;
    background: #1e293b;
    border: 1px solid #334155;
    padding: 0.5rem 0.75rem;
    border-radius: 8px;
    flex-wrap: wrap;
  }
  .field-inline {
    display: flex;
    align-items: center;
    gap: 0.35rem;
    font-size: 0.76rem;
    color: #cbd5e1;
    white-space: nowrap;
  }
  .spell-dc-chips {
    display: flex;
    gap: 0.8rem;
    margin-left: auto;
    font-size: 0.8rem;
    color: #93c5fd;
  }

  .actions-list {
    display: flex;
    flex-direction: column;
    gap: 0.32rem;
  }
  .action-row,
  .inv-row {
    display: flex;
    gap: 0.4rem;
    align-items: center;
  }
  .inv-row {
    background: #1e293b;
    border: 1px solid #334155;
    border-radius: 6px;
    padding: 0.35rem 0.6rem;
    font-size: 0.78rem;
  }
  .inv-name {
    flex: 1;
  }

  .action-roll {
    flex: 1;
    display: flex;
    justify-content: space-between;
    align-items: center;
    background: #1e293b;
    border: 1px solid #334155;
    color: #f8fafc;
    padding: 0.42rem 0.7rem;
    border-radius: 6px;
    cursor: pointer;
    font-size: 0.8rem;
  }
  .action-roll:hover {
    background: #2563eb;
    border-color: #3b82f6;
  }
  .sp-lvl {
    margin-left: 0.4rem;
    color: #93c5fd;
  }
  .conc-badge {
    margin-left: 0.35rem;
    background: #7e22ce;
    color: #f3e8ff;
    padding: 0.08rem 0.35rem;
    border-radius: 4px;
    font-size: 0.68rem;
  }

  .action-del {
    background: transparent;
    border: 1px solid #334155;
    color: #fca5a5;
    border-radius: 6px;
    padding: 0.35rem 0.55rem;
    cursor: pointer;
  }

  .add-row {
    display: flex;
    gap: 0.35rem;
    flex-wrap: wrap;
  }
  .add-row input[type='text']:first-child,
  .add-row select:first-child {
    flex: 1;
    min-width: 140px;
  }

  .coins-row {
    display: grid;
    grid-template-columns: repeat(5, 1fr);
    gap: 0.45rem;
  }
  .coins-row label {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 0.2rem;
    font-size: 0.72rem;
    color: #fde047;
    background: #1e293b;
    border: 1px solid #334155;
    border-radius: 6px;
    padding: 0.35rem;
  }
  .coins-row input {
    text-align: center;
  }

  .overweight {
    color: #ef4444;
  }

  .vis-inline {
    display: flex;
    align-items: center;
    gap: 0.35rem;
    font-size: 0.75rem;
    color: #cbd5e1;
  }
  .w-xs {
    width: 54px !important;
  }
  .w-sm {
    width: 66px !important;
  }
  .w-md {
    width: 120px !important;
  }

  .btn-add {
    background: #334155;
    color: white;
    border: none;
    border-radius: 6px;
    padding: 0.35rem 0.75rem;
    cursor: pointer;
    font-size: 0.78rem;
    white-space: nowrap;
  }

  textarea,
  input[type='text'],
  input[type='number'],
  select {
    background: #1e293b;
    border: 1px solid #334155;
    color: #f8fafc;
    padding: 0.32rem 0.5rem;
    border-radius: 6px;
    font-size: 0.8rem;
    width: 100%;
    font-family: inherit;
  }

  .sheet-footer {
    display: flex;
    justify-content: flex-end;
    gap: 0.5rem;
    padding: 0.7rem 1rem;
    background: #0b1120;
    border-top: 1px solid #1e293b;
  }
  .btn-cancel {
    background: #1e293b;
    color: #e2e8f0;
    border: 1px solid #334155;
    border-radius: 6px;
    padding: 0.4rem 0.9rem;
    cursor: pointer;
  }
  .btn-save {
    background: #2563eb;
    color: white;
    border: none;
    border-radius: 6px;
    padding: 0.4rem 1rem;
    font-weight: 600;
    cursor: pointer;
  }
  .xp-bar-row {
    background: #0b1120;
    border: 1px solid #1e293b;
    border-radius: 8px;
    padding: 0.45rem 0.65rem;
    display: flex;
    align-items: center;
    gap: 0.65rem;
    flex-wrap: wrap;
  }
  .xp-info {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    font-size: 0.76rem;
    color: #94a3b8;
  }
  .xp-info label {
    display: flex;
    align-items: center;
    gap: 0.35rem;
  }
  .w-xp {
    width: 78px;
    background: #0f172a;
    border: 1px solid #334155;
    border-radius: 5px;
    color: #f8fafc;
    padding: 0.15rem 0.35rem;
    font-size: 0.78rem;
  }
  .xp-track {
    flex: 1;
    min-width: 120px;
    height: 8px;
    background: #1e293b;
    border-radius: 999px;
    overflow: hidden;
  }
  .xp-fill {
    height: 100%;
    background: linear-gradient(90deg, #3b82f6, #22c55e);
  }
  .btn-lvl-up {
    background: #15803d;
    border: 1px solid #22c55e;
    color: #f0fdf4;
    border-radius: 6px;
    padding: 0.25rem 0.6rem;
    font-size: 0.74rem;
    font-weight: 700;
    cursor: pointer;
  }
</style>
