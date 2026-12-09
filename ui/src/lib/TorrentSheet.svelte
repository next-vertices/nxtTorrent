<script>
  import { tr } from './i18n.js';
  import { bytes, rate, pct, num, ratioTxt, dateOnly, STATUS, diagnose } from './format.js';
  import { api, qs, ApiError } from './api.js';
  import { copyText } from './clipboard.js';
  import { toast } from './toast.svelte.js';
  import Sheet from './ui/Sheet.svelte';
  import Button from './ui/Button.svelte';
  import Badge from './ui/Badge.svelte';
  import Progress from './ui/Progress.svelte';
  import Icon from './ui/Icon.svelte';

  let { hash, items, onclose, onpause, onresume, onremove, onplacement, onrecheck, onadopt } = $props();

  // La ligne vient de la page affichée et se met à jour en direct ; on garde le dernier état connu si elle disparaît
  // (filtre modifié, torrent supprimé) pour ne pas vider le panneau sous les yeux de l'utilisateur.
  let snap = $state(null);
  $effect(() => {
    const t = items.find((x) => x.infohash === hash);
    if (t) snap = t;
  });
  const t = $derived(snap);
  const notes = $derived(t ? diagnose(t) : []);

  async function copy(text) {
    try {
      if (!(await copyText(text))) throw new Error('copie refusée');
      toast.success(tr('Copié dans le presse-papiers.'));
    } catch {
      toast.error(tr('Copie impossible dans ce navigateur.'));
    }
  }
  // Fichiers et trackers : lus à la demande dans le client du nœud choisi (trop lourds pour le flux en direct).
  let detail = $state(null);
  let detailBusy = $state(false);
  let detailError = $state('');
  let detailNode = $state('');
  const carriers = $derived((t?.nodes ?? []).filter((n) => n.node_online && n.status !== 'waiting'));
  const TRACKER_STATE = [tr('Inconnu'), tr('Désactivé'), tr('Pas encore contacté'), tr('Fonctionne'), tr('Mise à jour'), tr('Erreur')];
  const TRACKER_TONE = ['neutral', 'neutral', 'neutral', 'ok', 'info', 'bad'];

  async function loadDetail(node) {
    const id = node || detailNode || carriers[0]?.node_id;
    if (!id) return;
    detailNode = id;
    detailBusy = true;
    detailError = '';
    try {
      detail = await api('GET', `/torrents/${t.infohash}/detail${qs({ node: id })}`);
    } catch (e) {
      detail = null;
      detailError = e instanceof ApiError ? e.message : tr('Échec');
    } finally {
      detailBusy = false;
    }
  }
  const PRIO = [tr('Ignoré'), '', tr('Priorité haute')];
  const ROLE = { primary: 'Principal', replica: 'Copie' };
  const REPL = {
    swarm: tr('copie entre nœuds par BitTorrent'),
    waiting_file: tr('attend le fichier .torrent (demandé à un nœud)'),
    shared: tr('fichiers supposés déjà présents sur les nœuds cibles'),
  };
  const PHASE = {
    Transfer: tr('copie depuis les autres nœuds (BitTorrent)'),
    Retarget: tr('retour au torrent d’origine'),
    Adding: tr('ajout en pause'),
    Rechecking: tr('vérification des données'),
  };
  const ICON = { bad: 'alert', warn: 'alert', info: 'info' };
  const PROG_TONE = { seeding: 'ok', downloading: 'info', checking: 'warn', error: 'bad' };
</script>

{#if t}
  {@const st = STATUS[t.status] ?? { label: t.status, tone: 'neutral' }}
  <Sheet title={t.name} subtitle={t.managed ? tr('Géré par nxtTorrent') : tr('Présent dans le client, non géré')} {onclose}>
    <div class="row wrap">
      <Badge tone={st.tone} dot>{st.label}</Badge>
      {#if !t.managed}<Badge>{tr('Non géré')}</Badge>{/if}
    </div>

    {#if notes.length}
      <div class="stack" aria-label={tr('Diagnostic')}>
        {#each notes as n (n.title)}
          <div class="callout {n.tone}">
            <Icon name={ICON[n.tone]} size={16} />
            <div class="stack tight">
              <strong>{n.title}</strong>
              <span>{n.text}</span>
            </div>
          </div>
        {/each}
      </div>
    {/if}

    {#if t.nodes.length}
      <div class="stack">
        <div class="row between">
          <span class="small muted">{t.size ? tr('{progress} sur {size}', { progress: bytes(t.size * t.progress), size: bytes(t.size) }) : 'Progression'}</span>
          <strong class="tnum small">{pct(t.progress)}</strong>
        </div>
        <Progress value={t.progress} tone={PROG_TONE[t.status] ?? 'neutral'} height={8} label={tr('Progression')} />
      </div>
    {/if}

    <dl>
      <div><dt>{tr('Taille')}</dt><dd class="tnum">{t.size ? bytes(t.size) : '—'}</dd></div>
      <div><dt>{t.nodes.length > 1 ? tr('Débit (tous nœuds)') : tr('Débit')}</dt><dd class="tnum"><span class="d">↓ {rate(t.dl_rate)}</span> <span class="u">↑ {rate(t.ul_rate)}</span></dd></div>
      <div><dt>{tr('Envoyé / téléchargé')}</dt><dd class="tnum"><span class="u">↑ {t.uploaded ? bytes(t.uploaded) : '—'}</span> <span class="d">↓ {t.downloaded ? bytes(t.downloaded) : '—'}</span></dd></div>
      <div><dt>{tr('Ratio')}</dt><dd class="tnum">{ratioTxt(t.ratio)}</dd></div>
      <div><dt>{tr('Ajouté le')}</dt><dd>{t.added_on ? dateOnly(t.added_on) : 'inconnu'}</dd></div>
      <div><dt>{tr('Pairs connectés')}</dt><dd class="tnum">{t.peers_connected ? `${num(t.peers_connected)}${t.peers_active ? ` (${num(t.peers_active)} actifs)` : ''}` : '—'}</dd></div>
      <div><dt>{tr('Essaim (tracker)')}</dt><dd class="tnum">{#if t.swarm_seeds || t.swarm_leechers}<span class="u">{num(t.swarm_seeds)}</span> {tr('complets ·')} <span class="d">{num(t.swarm_leechers)}</span> {tr('incomplets')}{:else}<span class="faint">{tr('inconnu')}</span>{/if}</dd></div>
      <div class="wide"><dt>{tr('Tracker')}</dt><dd class="mono">{t.tracker || 'inconnu'}</dd></div>
      <div><dt>{tr('Dossier')}</dt><dd class="mono">{t.save_subdir || '/'}</dd></div>
      <div><dt>{tr('Réplication')}</dt><dd>{t.replicate_group ? `vers « ${t.replicate_group} »` : 'aucune'}{#if REPL[t.replication]}<span class="xs faint"> · {REPL[t.replication]}</span>{/if}</dd></div>
      <div class="wide"><dt>{tr('Labels requis')}<button type="button" class="edit" onclick={() => onplacement(t)}><Icon name="edit" size={11} stroke={2.5} /> {tr('Modifier')}</button></dt><dd class="row wrap">{#each t.requires as l (l)}<Badge mono>{l}</Badge>{:else}<span class="faint">{tr("aucun : n'importe quel nœud convient")}</span>{/each}</dd></div>
    </dl>

    <section class="stack">
      <h3>{tr('Nœuds ({length})', { length: t.nodes.length })}</h3>
      {#each t.nodes as n (n.node_id)}
        {@const ns = STATUS[n.status] ?? { label: n.status, tone: 'neutral' }}
        <div class="nrow" class:off={!n.node_online}>
          <div class="row between">
            <span class="row nm"><i class="pip" class:on={n.node_online} title={n.node_online ? tr('Connecté') : tr('Hors ligne')}></i><span class="truncate">{n.node}</span></span>
            <span class="row">
              <Badge>{ROLE[n.role] ?? n.role}</Badge>
              <Badge tone={ns.tone} dot>{ns.label}</Badge>
            </span>
          </div>
          <div class="pw"><Progress value={n.progress} tone={PROG_TONE[n.status] ?? 'neutral'} height={4} label={tr('Progression sur {node}', { node: n.node })} /><span class="xs tnum">{pct(n.progress)}</span></div>
          {#if n.status !== 'waiting'}
            <span class="xs tnum nstats"><span class="d">↓ {rate(n.dl_rate)}</span> <span class="u">↑ {rate(n.ul_rate)}</span> {tr('· envoyé {sent}', { sent: n.uploaded ? bytes(n.uploaded) : '—' })}{n.downloaded ? ` ${tr('· reçu {recv}', { recv: bytes(n.downloaded) })}` : ''} {tr('· ratio {ratio}', { ratio: ratioTxt(n.ratio) })}</span>
          {/if}
          {#if n.peers_connected}<span class="xs faint">{tr('{n} pair connecté|{n} pairs connectés', { n: n.peers_connected })}{n.peers_active ? `, ${tr('{n} actifs', { n: num(n.peers_active) })}` : ''}</span>{/if}
          {#if n.save_path}<span class="xs path" title={n.save_path}><Icon name="folder" size={12} /> <span class="mono">{n.save_path}</span><Button variant="ghost" size="icon" icon="copy" label={tr('Copier le chemin')} onclick={() => copy(n.save_path)} /></span>{/if}
          {#if n.completed_on}<span class="xs faint">{tr('Terminé le {date}', { date: dateOnly(n.completed_on) })}</span>{/if}
          {#if n.message}<p class="msg xs"><Icon name={n.status === 'error' ? 'alert' : 'info'} size={12} /> {n.message}</p>{/if}
          {#if !n.node_online}<span class="xs faint">{tr('Nœud hors ligne : dernier état connu.')}</span>{/if}
          {#if n.phase && n.phase !== 'Active'}<span class="xs faint">{tr('Réplication : {phase}', { phase: PHASE[n.phase] ?? n.phase })}</span>{/if}
        </div>
      {:else}
        <p class="small muted">{tr("Aucun nœud ne porte ce torrent pour l'instant.")}</p>
      {/each}
    </section>

    {#if t.members?.length}
      <section class="stack">
        <h3>{tr('Même contenu sur {n} autre tracker|Même contenu sur {n} autres trackers', { n: t.members.length })}</h3>
        <p class="xs faint">{tr('Ajoutés par Multi-trackers sur les mêmes fichiers : un seul stockage, plusieurs ratios. Les débits et les pairs ci-dessus les incluent.')}</p>
        {#each t.members as m (m.infohash)}
          {@const ms = STATUS[m.status] ?? { label: m.status, tone: 'neutral' }}
          <div class="nrow" class:off={!m.node_online}>
            <div class="row between">
              <span class="row nm"><Badge mono>{m.tracker || 'tracker inconnu'}</Badge>{#if m.linked}<Badge title={tr("Liens physiques vers les fichiers de l'original : aucun espace disque en plus")}>{tr('liens')}</Badge>{/if}<span class="xs faint truncate">{m.node}</span></span>
              <Badge tone={ms.tone} dot>{ms.label}</Badge>
            </div>
            <div class="pw"><Progress value={m.progress} tone={PROG_TONE[m.status] ?? 'neutral'} height={4} label={tr('Progression sur {tracker}', { tracker: m.tracker })} /><span class="xs tnum">{pct(m.progress)}</span></div>
            <span class="xs faint">{tr('↑ {up} · envoyé {sent} · ratio {ratio}', { up: rate(m.ul_rate), sent: bytes(m.uploaded), ratio: ratioTxt(m.ratio) })}{m.peers_connected ? ` · ${tr('{n} pair|{n} pairs', { n: m.peers_connected })}` : ''}</span>
            {#if m.message}<p class="msg xs"><Icon name="alert" size={12} /> {m.message}</p>{/if}
          </div>
        {/each}
      </section>
    {/if}

    {#if !t.managed}
      <p class="callout"><Icon name="info" size={15} /><span>{tr("Ce torrent a été ajouté directement dans le client du nœud. Dès que vous le pilotez ici (pause, labels, suppression…), nxtTorrent le prend en charge, sans rien télécharger de nouveau ni déplacer.")}</span></p>
    {/if}

    <details class="tech" ontoggle={(e) => { if (e.currentTarget.open && !detail && !detailBusy) loadDetail(); }}>
      <summary>{tr('Fichiers et trackers')}</summary>
      {#if !carriers.length}
        <p class="xs faint">{tr('Aucun nœud connecté ne porte ce torrent : rien à lire pour le moment.')}</p>
      {:else}
        {#if carriers.length > 1}
          <div class="row wrap">
            {#each carriers as n (n.node_id)}
              <Button variant={detailNode === n.node_id ? 'primary' : 'outline'} size="sm" onclick={() => loadDetail(n.node_id)}>{n.node}</Button>
            {/each}
          </div>
        {/if}
        {#if detailBusy}
          <p class="xs faint">{tr('Chargement…')}</p>
        {:else if detailError}
          <p class="callout bad" role="alert"><Icon name="alert" size={15} /><span>{detailError}</span></p>
        {:else if detail}
          {#if detail.piece_size || detail.comment}
            <p class="xs faint">{#if detail.piece_size}{tr('Taille des pièces : {size}', { size: bytes(detail.piece_size) })}{/if}{#if detail.piece_size && detail.comment} · {/if}{detail.comment}</p>
          {/if}
          {#if detail.trackers.length}
            <h3>{tr('Trackers')}</h3>
            <ul class="dlist">
              {#each detail.trackers as k, i (i)}
                <li>
                  <span class="truncate mono">{k.host || '—'}</span>
                  <Badge tone={TRACKER_TONE[k.status] ?? 'neutral'} dot>{TRACKER_STATE[k.status] ?? TRACKER_STATE[0]}</Badge>
                  {#if k.seeds || k.leechers}<span class="xs faint tnum">{tr('{s} sources · {l} téléchargeurs', { s: num(k.seeds), l: num(k.leechers) })}</span>{/if}
                  {#if k.message}<span class="xs faint trunc">{k.message}</span>{/if}
                </li>
              {/each}
            </ul>
          {/if}
          <h3>{tr('Fichiers ({n})', { n: detail.files.length })}</h3>
          <ul class="dlist files">
            {#each detail.files as f, i (i)}
              <li>
                <span class="truncate mono" title={f.path}>{f.path}</span>
                <span class="xs faint tnum">{bytes(f.size)} · {pct(f.progress)}</span>
                {#if PRIO[f.priority]}<Badge tone={f.priority === 0 ? 'neutral' : 'info'}>{PRIO[f.priority]}</Badge>{/if}
              </li>
            {/each}
          </ul>
          {#if detail.files_truncated}<p class="xs faint">{tr('Liste tronquée aux 2000 premiers fichiers.')}</p>{/if}
        {/if}
      {/if}
    </details>

    <details class="tech">
      <summary>{tr('Détails techniques')}</summary>
      <div class="row between"><code class="mono ih">{t.infohash}</code><Button variant="ghost" size="icon" icon="copy" label={tr("Copier l'infohash")} onclick={() => copy(t.infohash)} /></div>
    </details>

    {#snippet footer()}
      {#if !t.managed}
        <Button variant="outline" icon="check" onclick={() => onadopt(t.infohash)}>{tr('Prendre en charge')}</Button>
      {/if}
      {#if t.paused}
        <Button variant="outline" icon="play" onclick={() => onresume(t.infohash)}>{tr('Reprendre')}</Button>
      {:else}
        <Button variant="outline" icon="pause" onclick={() => onpause(t.infohash)}>{tr('Mettre en pause')}</Button>
      {/if}
      <Button variant="outline" icon="refresh" onclick={() => onrecheck(t.infohash)}>{tr('Revérifier')}</Button>
      <span class="grow"></span>
      <Button variant="danger" icon="trash" onclick={() => onremove(t)}>{tr('Supprimer')}</Button>
    {/snippet}
  </Sheet>
{/if}

<style>
  .dlist { list-style: none; margin: 0.4rem 0 0.8rem; padding: 0; display: flex; flex-direction: column; gap: 0.35rem; }
  .dlist li { display: grid; grid-template-columns: minmax(0, 1fr) auto auto; gap: 0.6rem; align-items: center; font-size: 0.75rem; }
  .dlist .trunc { grid-column: 1 / -1; overflow-wrap: anywhere; }
  .dlist.files { max-height: 18rem; overflow: auto; }
  .path { display: flex; align-items: center; gap: 0.3rem; min-width: 0; color: var(--text-2); }
  .path .mono { overflow-wrap: anywhere; }
  dl { margin: 0; display: grid; grid-template-columns: 1fr 1fr; gap: 0.9rem 1rem; padding: 1rem 0; border-block: 1px solid var(--border); }
  .wide { grid-column: 1 / -1; }
  dt { font-size: 0.6875rem; color: var(--text-3); text-transform: uppercase; letter-spacing: 0.05em; margin-bottom: 0.2rem; }
  dd { margin: 0; font-size: 0.8125rem; font-weight: 550; word-break: break-word; }
  .d { color: var(--chart-dl); } .u { color: var(--chart-ul); }
  h3 { font-size: 0.8125rem; }
  dt { display: flex; align-items: center; gap: 0.5rem; }
  .edit { appearance: none; border: 0; background: transparent; color: var(--text-2); display: inline-flex; align-items: center; gap: 0.25rem; font: inherit; font-size: 0.6875rem; text-transform: none; letter-spacing: 0; cursor: pointer; padding: 0; text-decoration: underline; text-underline-offset: 2px; }
  .edit:hover { color: var(--text); }
  .tight { gap: 0.15rem; }
  .callout strong { font-weight: 650; }
  .nrow { display: flex; flex-direction: column; gap: 0.45rem; padding: 0.7rem 0.8rem; border: 1px solid var(--border); border-radius: 9px; background: var(--surface-2); }
  .nrow.off { opacity: 0.75; }
  .nm { font-weight: 550; font-size: 0.8125rem; min-width: 0; }
  .pip { width: 0.5rem; height: 0.5rem; border-radius: 50%; background: var(--text-3); flex: none; }
  .pip.on { background: var(--ok); }
  .msg { color: var(--text-2); display: flex; gap: 0.35rem; align-items: flex-start; line-height: 1.4; word-break: break-word; }
  .pw { display: flex; align-items: center; gap: 0.6rem; }
  .pw :global(.track) { flex: 1; }
  .pw span { width: 2.6rem; text-align: right; color: var(--text-2); }
  .tech { font-size: 0.8125rem; color: var(--text-2); }
  .tech summary { cursor: pointer; font-weight: 550; margin-bottom: 0.5rem; }
  .ih { word-break: break-all; font-size: 0.75rem; }
</style>
