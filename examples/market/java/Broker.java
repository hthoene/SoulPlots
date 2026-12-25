package soulplots.example;

import java.util.List;
import java.util.Map;
import java.util.UUID;
import org.bukkit.command.Command;
import org.bukkit.command.CommandSender;
import org.bukkit.plugin.java.JavaPlugin;
import org.openbukkit.apis.Data;
import org.openbukkit.apis.PluginApi;
import org.openbukkit.apis.PluginApis;
import org.openbukkit.apis.PluginCallException;

/**
 * Uses SoulPlots from Java: the fields are those of {@code docs/api.md}. It hears what becomes of plots,
 * their ground and clusters and who comes to them, and keeps the plot it guards as it is.
 *
 * <p>{@code /broker} does one thing and logs what came of it: {@code guard <plot>}, {@code name <plot>
 * <name>}, {@code owners <plot>}, {@code clear <plot>}, {@code look <plot> <value>}, {@code swap <plot>
 * <flag> <text> <version>}, {@code saved <plot> <value> <version>}.
 */
public final class Broker extends JavaPlugin {
    private static final String AREA = "world";
    private PluginApi soulPlots;
    private String guarded = "";

    @Override
    public void onEnable() {
        PluginApis apis = PluginApis.of(this);
        soulPlots = apis.find("soulplots", 1, 2);
        // The names that end in -fields: those without it say the same as lines of text, which Java
        // plugins do not hear.
        apis.on("soulplots:ask-fields", event -> {
            Data asked = event.data();
            // A question about a cluster names no plot.
            String plot = asked.fields().get("plot") instanceof String id ? id : "a cluster";
            boolean isKept = plot.equals(guarded);
            event.setCancelled(isKept);
            say((isKept ? "keeps " : "lets go ") + plot + ": " + asked.text("what") + " " + asked.data("more"));
        });
        apis.on("soulplots:plot-fields", event -> {
            Data told = event.data();
            Object plot = told.fields().get("plot");
            say("hears: " + told.text("change") + " "
                    + (plot instanceof Data one ? one.text("plot") + " " + one.fields().get("flags") : "all")
                    + ", different " + told.fields().get("differs") + ", by " + told.fields().get("by"));
        });
        apis.on("soulplots:saved", event ->
                say("hears: the plots are saved: " + event.data().get("saved") + " " + event.data().get("text")));
        apis.on("soulplots:cluster-fields", event -> say("hears: " + event.data().text("change") + " cluster "
                + event.data().text("cluster") + " from " + event.data().text("from") + " to " + event.data().text("to")
                + " of " + event.data().uuid("owner")));
        apis.on("soulplots:ground-fields", event ->
                say("hears: " + event.data().text("work") + " is done on " + event.data().list("plots")));
        apis.on("soulplots:crossed-fields", event -> {
            Map<String, Object> told = event.data().fields();
            say("hears: " + event.data().uuid("player") + " from " + place(told.get("left")) + " to "
                    + place(told.get("entered")) + " by " + told.get("way"));
        });
    }

    private static String place(Object spot) {
        return spot instanceof Data plot ? plot.text("plot") : "nowhere";
    }

    @Override
    public boolean onCommand(CommandSender sender, Command command, String label, String[] words) {
        String deed = words.length > 0 ? words[0] : "";
        String plot = words.length > 1 ? words[1] : "";
        try {
            say(deed + ": " + switch (deed) {
                case "guard" -> guarded = plot;
                case "name" -> soulPlots.call("plot.change", which(plot).with("alias", words[2]));
                case "owners" -> soulPlots.call("plot.get", which(plot)).list("owners");
                case "clear" -> soulPlots.call("plot.work",
                        which(plot).with("id", UUID.randomUUID()).with("work", "clear"));
                case "look" -> version(plot, words[2]);
                case "swap" -> swap(plot, words[2], words[3], words[4]);
                case "saved" -> soulPlots.call("plots.saved", new Data().with("plots",
                        List.of(which(plot).with("versions", new Data().with(words[2], words[3])))));
                default -> "?";
            });
        } catch (PluginCallException failed) {
            say(deed + ": " + failed.code() + ", " + failed.getMessage());
        }
        return true;
    }

    /** The version of one value of a plot; {@code none} if there is no such value. */
    private String version(String plot, String value) {
        Data answer = soulPlots.call("plot.get", which(plot).with("versions", true));
        Object version = answer.get("versions") instanceof Data all ? all.get(value) : null;
        return version == null ? "none" : version.toString();
    }

    /** Sets a flag, but only if nobody has changed it since this version of it was read. */
    private String swap(String plot, String flag, String text, String seen) {
        Data answer = soulPlots.call("plot.change", which(plot).with("versions", true)
                .with("flags", new Data().with(flag, text))
                .with("expects", new Data().with("flags." + flag, seen)));
        if (answer.get("refused") == null) {
            return "changed, now " + answer.list("plots");
        }
        return "refused, " + answer.text("refused") + " " + answer.list("conflicts");
    }

    private static Data which(String plot) {
        return new Data().with("area", AREA).with("plot", plot);
    }

    private void say(String text) {
        getLogger().info("broker " + text);
    }
}
