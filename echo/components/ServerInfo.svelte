<!-- echo: your homeserver's own page (MSC4079: a text and links its admin
     publishes), in the empty pane when no room is open (EmptyPane.svelte).
     echo/core/server_info.rs fetches it, keeps the last good copy and cleans
     it; nothing shows when there is none, and it never asks for attention.
     Each link shows where it really leads. -->
<script lang="ts">
  import type { MatrixLink, ServerInfoLinkView, ServerInfoView } from '#src/generated/protocol';
  import { goto } from '$app/navigation';
  import { resolve } from '$app/paths';
  import EnvelopeIcon from 'phosphor-svelte/lib/EnvelopeSimpleIcon';
  import GlobeIcon from 'phosphor-svelte/lib/GlobeIcon';
  import HashIcon from 'phosphor-svelte/lib/HashIcon';
  import { useCoreClient } from '#lib/core/context.js';
  import FormattedBody from '#lib/features/room/messages/FormattedBody.svelte';
  import { splitVia } from '#lib/rooms/join-address.js';
  import { parseMatrixLink } from '#lib/rooms/matrix-link.js';
  import { roomSectionPath } from '#lib/rooms/permalink.js';
  import { useRoomList } from '#lib/rooms/room-list.svelte.js';
  import { formatDate } from '#lib/ui/date-time.js';
  import Avatar from '#lib/ui/primitives/Avatar.svelte';

  // The core only asks the server once its copy is out of date.
  const CHECK_MS = 60 * 60 * 1000;

  const core = useCoreClient();
  const roomList = useRoomList();
  let info = $state.raw<ServerInfoView | null>(null);

  $effect(() => {
    if (core.status !== 'ready') return;
    let current = true;
    const load = async (cached: boolean): Promise<void> => {
      try {
        const next = await core.rpc.session.serverInfo({ cached });
        if (current) info = next;
      } catch (error) {
        console.debug('[echo server info] not loaded', error);
      }
    };
    void load(true).then(() => (current ? load(false) : undefined));
    const timer = setInterval(() => void load(false), CHECK_MS);
    return () => {
      current = false;
      clearInterval(timer);
    };
  });

  function openMatrixLink(link: MatrixLink, href: string): void {
    const path =
      link.kind === 'user'
        ? resolve('/(app)/to/[...permalink]', { permalink: encodeURIComponent(link.user_id) })
        : roomSectionPath(
            roomList.rooms,
            link.room_id,
            link.kind === 'event' ? link.event_id : null,
            splitVia(href).via
          );
    // eslint-disable-next-line svelte/no-navigation-without-resolve -- both branches resolve the route
    void goto(path);
  }

  function open(event: MouseEvent, link: ServerInfoLinkView): void {
    const target = parseMatrixLink(link.url);
    if (!target) return;
    event.preventDefault();
    openMatrixLink(target, link.url);
  }

  function iconFor(url: string) {
    if (url.startsWith('mailto:')) return EnvelopeIcon;
    return url.startsWith('matrix:') ? HashIcon : GlobeIcon;
  }
</script>

{#if info}
  <article class="echo-server-info" aria-labelledby="echo-server-info-title">
    <h1 id="echo-server-info-title">{info.server}</h1>
    {#if info.html}
      <div class="echo-server-info-text">
        <FormattedBody
          html={info.html}
          onMatrixLink={(link, anchor) => {
            openMatrixLink(link, anchor.href);
          }}
        />
      </div>
    {/if}
    {#if info.links.length > 0}
      <ul class="echo-server-info-links">
        {#each info.links as link, index (index)}
          {@const Icon = iconFor(link.url)}
          <li>
            <!-- eslint-disable svelte/no-navigation-without-resolve -- the server's own links, not echo's routes -->
            <a
              href={link.url}
              target="_blank"
              rel="noreferrer noopener"
              onclick={(event) => {
                open(event, link);
              }}
            >
              <!-- eslint-enable svelte/no-navigation-without-resolve -->
              {#if link.icon}
                <Avatar src={link.icon} name={link.name} size="small" uniform />
              {:else}
                <span class="echo-server-info-glyph" aria-hidden="true"><Icon /></span>
              {/if}
              <span class="echo-server-info-link">
                <span class="echo-server-info-name">{link.name}</span>
                {#if link.description}
                  <span class="echo-server-info-description">{link.description}</span>
                {/if}
                <span class="echo-server-info-destination">{link.destination}</span>
              </span>
            </a>
          </li>
        {/each}
      </ul>
    {/if}
    {#if info.updated_ts}
      <p class="echo-server-info-updated">Last updated: {formatDate(info.updated_ts)}</p>
    {/if}
  </article>
{/if}

<style>
  .echo-server-info {
    box-sizing: border-box;
    color: var(--echo-text);
    margin: auto;
    max-width: 38rem;
    padding: 2.5rem 2rem;
    width: 100%;
  }

  h1 {
    font-size: 1.375rem;
    font-weight: 700;
    margin: 0 0 0.75rem;
    overflow-wrap: anywhere;
  }

  .echo-server-info-text {
    line-height: 1.5;
    overflow-wrap: anywhere;
  }

  .echo-server-info-links {
    display: grid;
    gap: 0.25rem;
    list-style: none;
    margin: 1.25rem -0.75rem 0;
    padding: 0;
  }

  a {
    align-items: center;
    border-radius: 0.5rem;
    color: inherit;
    display: flex;
    gap: 0.75rem;
    padding: 0.5rem 0.75rem;
    text-decoration: none;
  }

  a:hover {
    background: var(--echo-entry-hover);
  }

  a:focus-visible {
    outline: var(--focus-ring-width) solid var(--focus-ring);
  }

  .echo-server-info-glyph {
    align-items: center;
    color: var(--echo-text-2);
    display: flex;
    flex: none;
    font-size: 1.25rem;
    height: 2rem;
    justify-content: center;
    width: 2rem;
  }

  .echo-server-info-link {
    display: grid;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .echo-server-info-name {
    font-weight: 600;
  }

  .echo-server-info-description,
  .echo-server-info-destination,
  .echo-server-info-updated {
    color: var(--echo-text-2);
    font-size: 0.8125rem;
  }

  .echo-server-info-updated {
    margin: 1.25rem 0 0;
  }
</style>
