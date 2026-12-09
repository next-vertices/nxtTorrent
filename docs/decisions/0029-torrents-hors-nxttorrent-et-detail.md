# 0029 — Torrents ajoutés hors nxtTorrent, ajouts en double, détail à la demande

**Statut :** accepté.

## Décisions

1. **Adoption plutôt que commandes directes.** Un torrent présent dans le client d'un nœud mais inconnu du master est
   « non géré ». Plutôt que d'ouvrir des commandes parallèles pour lui, le master l'**adopte** : il l'enregistre tel qu'il
   est (dossier, pause, terminé) avec une assignation `Active` sur le nœud qui l'a (le plus avancé = principal, les autres =
   copies). Rien n'est ajouté ni déplacé : la réconciliation ne trouve aucun écart. Un seul modèle ensuite : pause,
   reprise, revérification, suppression, labels s'appliquent comme pour tout torrent.
2. **Adoption d'office.** Pause, reprise, revérification, suppression et modification des labels adoptent d'abord un
   torrent non géré (`ensure_managed_as`). Le journal d'audit trace `torrent_adopted`. Le jeu de commandes de l'agent ne
   change pas.
3. **Un ajout ne perd jamais ses options.** Ajouter un torrent déjà actif répond 409 (« modifiez ses labels depuis sa
   fiche ») au lieu d'un succès qui ignorait labels, dossier et réplication. Un torrent supprimé revient avec les
   **nouveaux** labels ; avec un autre dossier, l'ajout est refusé.
4. **Détail à la demande, lecture seule.** `TorrentDetailCmd` (infohash seulement) demande à l'agent les fichiers, les
   trackers, la taille des pièces et le commentaire ; réponse `TorrentDetail`, comme `ListDir`. Trop lourd pour le heartbeat,
   donc jamais poussé. L'agent assainit tout avant l'envoi : trackers réduits à leur **hôte** (l'URL d'un tracker privé
   porte le passkey), messages sans URL, chemins relatifs et bornés (2000 fichiers). Le master revalide taille et champs.
5. **Chemin de téléchargement informatif.** `TorrentInfo.save_path` (chemin vu par le client) et `completed_on` sont
   affichés dans la fiche. Ils ne servent jamais de chemin de commande : les chemins des commandes restent relatifs à la
   racine de l'agent.

## Limites

- Un agent plus ancien ne répond pas à `TorrentDetailCmd` : la fiche affiche un délai dépassé jusqu'à sa mise à jour.
- Deluge ne donne ni date de fin ni état par tracker ; ruTorrent ne donne ni date de fin, ni message par tracker.
