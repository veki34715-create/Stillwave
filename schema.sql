begin;
create table public.stillwave_library (
  owner uuid not null default auth.uid() references auth.users(id) on delete cascade,
  section text not null check (section in ('liked','recent','albums','following','lists')),
  items jsonb not null check (jsonb_typeof(items)='array' and octet_length(items::text)<=4194304),
  revision uuid not null default gen_random_uuid(),
  primary key (owner, section)
);
alter table public.stillwave_library enable row level security;
revoke all on public.stillwave_library from public, anon, authenticated;
grant select, insert, update on public.stillwave_library to authenticated;
create policy own_library on public.stillwave_library for all to authenticated using ((select auth.uid())=owner) with check ((select auth.uid())=owner);
commit;
