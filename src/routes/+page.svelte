<script lang="ts">
  import '../app.css';
  import { onMount } from 'svelte';
  import { keyOf } from '$lib/os.svelte';
  import Search from '$lib/components/search/Search.svelte';
  import SettingsBox from '$lib/components/settings/Settings.svelte';
  import TitleBar from '$lib/components/layout/TitleBar.svelte';
  import FolderSidebar from '$lib/components/layout/FolderSidebar.svelte';
  import AsidePanel from '$lib/components/layout/AsidePanel.svelte';
  import StatusBar from '$lib/components/layout/StatusBar.svelte';
  import TabBar from '$lib/components/terminal/TabBar.svelte';
  import TerminalScreen from '$lib/components/terminal/TerminalScreen.svelte';
  import ImagePreview from '$lib/components/overlays/ImagePreview.svelte';
  import DoneBar from '$lib/components/overlays/DoneBar.svelte';
  import ContextMenu from '$lib/components/overlays/ContextMenu.svelte';
  import WarningToast from '$lib/components/overlays/WarningToast.svelte';
  import Tooltip from '$lib/components/overlays/Tooltip.svelte';
  import { terms } from '$lib/state/terminals';
  import { workspace } from '$lib/state/workspace.svelte';
  import { sessionTabs, startCombinedOrderSync, startTabKeeping } from '$lib/state/session-tabs.svelte';
  import { panels, startWindowWidth } from '$lib/state/panels.svelte';
  import { appearance } from '$lib/state/appearance.svelte';
  import { overlays } from '$lib/state/overlays.svelte';
  import { startAssetLoading } from '$lib/state/folder-activity.svelte';
  import { startHandoffReset } from '$lib/state/handoff.svelte';
  import { notices, readyLater, tell } from '$lib/state/notices.svelte';
  import { requests, pickResult, resumeSession, runCommand, runHere, teachCommand } from '$lib/state/requests.svelte';
  import { openRunLog } from '$lib/state/navigation.svelte';
  import { keys } from '$lib/state/keyboard.svelte';
  import { startApp, startFollowing } from '$lib/state/startup.svelte';

  const ws = workspace;
  const t = sessionTabs;
  const a = appearance;
  const ov = overlays;

  startHandoffReset();
  startWindowWidth();
  startCombinedOrderSync();
  startAssetLoading();
  startTabKeeping();
  onMount(startFollowing);
  onMount(startApp);
</script>

<svelte:window onkeydown={keys} />

<ImagePreview />

<div class="app">
  <TitleBar />

  <div class="body" style:--nav-w="{panels.widths.nav}px" style:--aside-w="{panels.widths.aside}px">
    {#if panels.navOn}<FolderSidebar />{/if}

    <main>
      <TabBar />
      <TerminalScreen />
      <StatusBar />
    </main>

    {#if panels.asideOn}<AsidePanel />{/if}
  </div>
</div>

<DoneBar />

<ContextMenu />

{#if ov.searching}
  <Search extra={ov.searchExtra} start={ov.scopeAt} seed={ov.seedQuery} plan={ov.planAt} current={ws.current} tab={t.sid} screen={() => terms[t.sid]?.text(60) ?? ''} harness={a.agent ?? ws.harness} agent={a.agent} icons={ws.icons} thinking={requests.thinking} ontune={a.tune} oncommand={runCommand} onteach={teachCommand} onlater={readyLater} ondone={(run, ok) => tell({ kind: 'done', run: { ...run, ok } })} onresume={resumeSession} onlog={(r) => openRunLog(r)} onpick={pickResult} onrun={runHere} onclose={() => ov.closeAndFocus(() => (ov.searching = false))} />
{/if}
{#if notices.quitWarn}
  <WarningToast text={notices.quitWarn} combo={keyOf('quit')} after="again quits anyway" />
{/if}
{#if notices.closeWarn}
  <WarningToast text={notices.closeWarn.text} last={notices.closeWarn.last} combo="⌘W" after="or × again closes it" />
{/if}
<Tooltip />
{#if ov.settingsOpen}
  <SettingsBox settings={a.settings} found={a.found} themes={a.themes.list} theme={a.themes.current} panels={{ folders: panels.showNav, log: panels.showAside }}
    onchange={a.setSettings} ontheme={a.applyTheme} onbg={a.setBg} onpanel={panels.toggle} onclose={() => ov.closeAndFocus(() => (ov.settingsOpen = false))} />
{/if}

<style>
  .app { height: 100vh; display: flex; flex-direction: column; }
  .body { flex: 1; display: flex; min-height: 0; }
  main { flex: 1; min-width: min(calc(480px * var(--panel-zoom, 1)), 100%); display: flex; flex-direction: column; background: var(--term-g); }
</style>
