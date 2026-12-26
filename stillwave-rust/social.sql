begin;
create table public.sw_profiles (
 id uuid primary key default auth.uid() references auth.users on delete cascade,
 handle text unique not null check (handle ~ '^[a-z0-9_]{3,24}$'),
 bio text not null default '' check (length(bio)<=160)
);
create table public.sw_links (
 sender uuid default auth.uid() references public.sw_profiles on delete cascade,
 recipient uuid references public.sw_profiles on delete cascade,
 primary key(sender,recipient), check(sender<>recipient)
);
create index sw_received on public.sw_links(recipient);
create table public.sw_rooms (
 host uuid primary key default auth.uid() references public.sw_profiles on delete cascade,
 track text not null check(track ~ '^[A-Za-z0-9_-]{11}$'),
 title text not null check(length(title)<=250),
 artist text not null check(length(artist)<=150),
 position real not null check(position between 0 and 43200),
 playing boolean not null,
 updated timestamptz not null default now()
);
alter table public.sw_profiles enable row level security;
alter table public.sw_links enable row level security;
alter table public.sw_rooms enable row level security;
revoke all on public.sw_profiles,public.sw_links,public.sw_rooms from public,anon,authenticated;
grant select,insert,update,delete on public.sw_profiles,public.sw_rooms to authenticated;
grant select,insert,delete on public.sw_links to authenticated;
create policy directory on public.sw_profiles for select to authenticated using(true);
create policy profile_owner on public.sw_profiles for all to authenticated using(id=auth.uid()) with check(id=auth.uid());
create policy participants on public.sw_links for select to authenticated using(auth.uid() in(sender,recipient));
create policy request on public.sw_links for insert to authenticated with check(sender=auth.uid());
create policy disconnect on public.sw_links for delete to authenticated using(auth.uid() in(sender,recipient));
create policy broadcast on public.sw_rooms for all to authenticated using(host=auth.uid()) with check(host=auth.uid());
create policy listen on public.sw_rooms for select to authenticated using(
 updated between now()-interval '16 seconds' and now()+interval '10 seconds'
 and exists(select from public.sw_links where sender=auth.uid() and recipient=host)
 and exists(select from public.sw_links where sender=host and recipient=auth.uid())
);
commit;
