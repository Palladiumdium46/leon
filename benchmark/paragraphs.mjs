// Context and three sets of independent statements in yes / no / unsure order.
// Omitted decisions contribute no sentence. All text here is synthetic.
const text = {
  images: [
    "I tried the gallery with photos from a recent trip. Uploads vary a lot in size, especially for photos straight from the camera.",
    ["Build thumbnails for the grid.", "Skip thumbnail generation.", "I'm undecided about generating thumbnails."],
    ["Keep a copy of every original image.", "Discard the original images after processing.", "I haven't decided whether we should retain the originals."],
    ["Convert incoming photos to WebP.", "Don't convert uploads to WebP.", "I'm unsure about converting uploads to WebP."],
  ],
  reports: [
    "I walked through the report with the operations team after the last review. They're using it in a few different ways.",
    ["Give them a CSV download for their spreadsheet.", "Leave out the CSV download.", "I'm still weighing the CSV download option."],
    ["Include raw totals for each category.", "Leave the raw totals out of this report.", "I'm unsure whether to include raw totals."],
    ["Send the report by email every week.", "Don't send weekly emails.", "I haven't decided about the weekly email."],
  ],
  editor: [
    "Je viens de relire plusieurs fichiers de tailles différentes dans le nouvel éditeur. Pour la première version, voilà mes préférences.",
    ["Enregistre les modifications automatiquement.", "Laisse la sauvegarde entièrement manuelle.", "J'hésite encore pour la sauvegarde automatique."],
    ["Montre les numéros de ligne dans la marge.", "Masque les numéros de ligne.", "Je ne sais pas si les numéros de ligne doivent être visibles."],
    ["Active le retour automatique à la ligne.", "Désactive le retour automatique à la ligne.", "J'hésite à activer le retour automatique à la ligne."],
  ],
  events: [
    "J'ai regardé la page du calendrier avec les associations locales. Le programme peut être très chargé pendant la saison.",
    ["Montre aussi les événements qui sont déjà terminés.", "Cache les événements passés.", "Je ne sais pas encore si les événements passés doivent rester visibles."],
    ["Regroupe les dates par semaine.", "Ne regroupe pas les événements par semaine.", "Je n'ai pas tranché sur le regroupement par semaine."],
    ["Ajoute un filtre pour choisir la ville.", "Évite d'ajouter un filtre par ville.", "J'hésite à ajouter un filtre par ville."],
  ],
  config: [
    "I checked the migration plan against the three services that share this loader. Here's where I landed for the first release.",
    ["Keep support for reading YAML so existing installs still work.", "Drop support for reading YAML entirely.", "I'm torn on whether the loader should still handle YAML."],
    ["Move the config into its own folder so the root stays tidy.", "Leave the config where it is next to the manifest.", "I haven't decided where the config should live yet."],
    ["Reject unknown keys so we catch typos early.", "Keep ignoring unknown keys like the old loader does.", "I don't know yet whether we should reject unknown keys."],
  ],
  cache: [
    "I looked through the traces from the last few sessions. There are a lot of repeated calls, especially when the connection is flaky.",
    ["Cache successful responses to save a round trip.", "Always fetch a fresh response even if the previous request succeeded.", "I'm undecided about caching successful requests."],
    ["Cache errors, since repeated failures put pressure on the server.", "Don't cache errors because a retry might succeed.", "I'm still on the fence about caching errors."],
    ["Clear the cache when the user signs out.", "Let the cache survive logout.", "I'm still thinking about what should happen to the cache at logout."],
  ],
  docs: [
    "I've been looking at how developers use the reference site. Most people get there from a link in an old issue.",
    ["Generate the API reference from the source code.", "Keep writing the API reference by hand.", "I'm unsure about generating the API reference."],
    ["Publish the docs on every commit so they stay current.", "Only publish docs for tagged releases.", "I haven't made up my mind about publishing docs on every commit."],
    ["Leave earlier versions on the site for users who haven't upgraded.", "Take previous versions offline.", "I'm not sure if previous versions should stay online."],
  ],
  mobile: [
    "I spent the morning switching between the browser and the app on a small phone. The tab bar is the part I use most.",
    ["Remember which tab I had selected when I left.", "Forget the last tab and always start on the home screen.", "I'm on the fence about remembering the last tab."],
    ["Open links in a fresh tab each time.", "Use the current tab for links.", "I can't decide if links need a separate tab."],
    ["Close inactive tabs to free memory.", "Leave inactive tabs open until I close them myself.", "I'm not sure about closing inactive tabs."],
  ],
  export: [
    "J'ai regardé les fichiers que l'équipe récupère à la fin de chaque mois. Pour la prochaine livraison, voilà ce que je propose.",
    ["Inclus les commentaires dans le fichier exporté.", "Laisse les commentaires en dehors de l'export.", "Je ne sais pas encore si on doit exporter les commentaires."],
    ["Embarque les pièces jointes pour avoir tout le dossier.", "Exclus les pièces jointes pour limiter le volume.", "J'hésite encore pour les pièces jointes."],
    ["Compresse le résultat pour faciliter le transfert.", "Garde le fichier final sans compression.", "Je n'ai pas tranché pour la compression du résultat."],
  ],
  logs: [
    "On a relu le compte rendu du dernier incident avec l'équipe support. Il y a plusieurs sujets autour du diagnostic.",
    ["Garde les journaux locaux pour faciliter le diagnostic.", "Arrête de conserver les journaux locaux.", "J'hésite à conserver les journaux locaux."],
    ["Affiche les erreurs dans la console pour qu'on les voie tout de suite.", "Évite d'afficher les erreurs dans la console.", "Je ne sais pas si les erreurs doivent apparaître dans la console."],
    ["Supprime les journaux dès qu'ils ont un mois.", "Ne supprime pas les journaux au bout d'un mois.", "Je ne suis pas sûr du délai d'un mois pour la suppression."],
  ],
  search: [
    "J'ai essayé plusieurs requêtes dans le catalogue avec des noms de villes et des titres de livres. Voilà mon avis pour la prochaine version.",
    ["Ignore les accents pour faciliter la saisie sur mobile.", "Tiens compte des accents pour distinguer les homonymes.", "J'hésite sur le traitement des accents."],
    ["Ignore la différence entre les majuscules et les minuscules.", "Respecte la casse quand tu compares les termes.", "Je n'ai pas tranché sur la sensibilité à la casse."],
    ["Trie les résultats par date en commençant par les plus récents.", "Garde uniquement le classement par pertinence sans tri par date.", "Je ne sais pas encore si un tri par date serait utile."],
  ],
  build: [
    "J'ai passé en revue le temps que prend la préparation des versions. Certaines machines sont déjà très sollicitées le vendredi.",
    ["Lance la suite de tests sur Linux.", "Saute les tests Linux pour cette livraison.", "Je ne sais pas encore si on lance les tests Linux."],
    ["Fais tourner les tests sur macOS.", "Ne lance pas les tests sur macOS.", "Je suis encore indécis sur les tests macOS."],
    ["Construis le paquet Windows pour la distribution.", "Laisse de côté la construction du paquet Windows.", "J'hésite à construire le paquet Windows."],
  ],
};

export function paragraph(topic, gold, active) {
  const [context, ...choices] = text[topic];
  return [context, ...active.map(i => choices[i]["YNU".indexOf(gold[i])])].join(" ");
}
