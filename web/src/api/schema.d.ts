/**
 * Made by `npm run api:generate` from `tetera-server --openapi`, by openapi-typescript: not to
 * be edited.
 */

export interface paths {
    "/action_invocations": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * List All Invocations
         * @description Every invocation the server is keeping, of every action.
         */
        get: operations["list_all_invocations_action_invocations_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/action_invocations/{id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Action Invocation
         * @description One invocation: its status, input, output, log and error.
         */
        get: operations["action_invocation_action_invocations__id__get"];
        put?: never;
        post?: never;
        /**
         * Delete Invocation
         * @description Cancel an invocation (`cancelaction`). The action stops at its next cancellation check.
         */
        delete: operations["delete_invocation_action_invocations__id__delete"];
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/action_invocations/{id}/output": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Action Invocation Output
         * @description The output of a completed invocation. When the output is a Blob, this is its data.
         */
        get: operations["action_invocation_output_action_invocations__id__output_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/blob/{blob_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Download Blob
         * @description A Blob's data, while an invocation or the Thing still holds it.
         */
        get: operations["download_blob_blob__blob_id__get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/thing_descriptions/": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Thing Descriptions
         * @description The Thing Description of every Thing, by name.
         */
        get: operations["thing_descriptions_thing_descriptions__get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/things/": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Thing Paths
         * @description The URL of every Thing's Thing Description, by name.
         */
        get: operations["thing_paths_things__get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/.well-known/wot": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Thing Description Directory
         * @description The TD of this server's Thing Description Directory (W3C WoT Discovery).
         */
        get: operations["well_known_wot__well_known_wot_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/directory/things": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Thing Descriptions
         * @description Every Thing's TD, sorted by `id`. With `limit`, a page, with `next` and `canonical` links.
         */
        get: operations["directory_things_directory_things_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/directory/things/{id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Thing Description
         * @description One TD, by its `id`.
         */
        get: operations["directory_thing_directory_things__id__get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/system/build": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * What it is built from: the commit, the commit's date, and where its source is kept.
         * @description ## What it is built from: the commit, the commit's date, and where its source is kept.
         *
         *     What it is built from: the commit, the commit's date, and where its source is kept.
         */
        get: operations["get_property_system_build_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/system/compute": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Where the camera renders: the GPU, its memory and driver, or the CPU and why.
         * @description ## Where the camera renders: the GPU, its memory and driver, or the CPU and why.
         *
         *     Where the camera renders: the GPU, its memory and driver, or the CPU and why.
         */
        get: operations["get_property_system_compute_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/system/disks": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * The disks of the data root and the scratch root: their size and free space, bytes.
         * @description ## The disks of the data root and the scratch root: their size and free space, bytes.
         *
         *     The disks of the data root and the scratch root: their size and free space, bytes.
         */
        get: operations["get_property_system_disks_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/system/memory": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * The host's memory, bytes.
         * @description ## The host's memory, bytes.
         *
         *     The host's memory, bytes.
         */
        get: operations["get_property_system_memory_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/system/platform": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * The operating system: the kernel, the distribution, and WSL's version.
         * @description ## The operating system: the kernel, the distribution, and WSL's version.
         *
         *     The operating system: the kernel, the distribution, and WSL's version.
         */
        get: operations["get_property_system_platform_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/system/uptime": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * How long the server has run, whole seconds.
         * @description ## How long the server has run, whole seconds.
         *
         *     How long the server has run, whole seconds.
         */
        get: operations["get_property_system_uptime_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/system/version": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Tetera's version.
         * @description ## Tetera's version.
         *
         *     Tetera's version.
         */
        get: operations["get_property_system_version_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/system/properties": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Read All Properties
         * @description Every property of `system` (`readallproperties`), or their changes (`observeallproperties`).
         */
        get: operations["read_all_properties_system_properties_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/system/": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Thing Description
         * @description The W3C Thing Description of `system`: its properties, actions and events, and how to use them.
         */
        get: operations["things_system_system__get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/simulation/clear": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of clear.
         * @description List all the invocations of clear that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_simulation_clear_get"];
        put?: never;
        /**
         * Clears the imperfections that last until cleared: the camera's stall. The stage's
         * @description ## Clears the imperfections that last until cleared: the camera's stall. The stage's
         *
         *     Clears the imperfections that last until cleared: the camera's stall. The stage's
         *     alarm and limit clear when it is homed.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_simulation_clear_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/simulation/devices": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Which driver each device is: the sample, the target, the truths and the camera's
         * @description ## Which driver each device is: the sample, the target, the truths and the camera's
         *
         *     Which driver each device is: the sample, the target, the truths and the camera's
         *     faults are the simulator's camera's, the stage's faults the virtual stage's (P5.03c″).
         */
        get: operations["get_property_simulation_devices_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/simulation/ground_truth": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of ground_truth.
         * @description List all the invocations of ground_truth that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_simulation_ground_truth_get"];
        put?: never;
        /**
         * The ground truth of the sample on the stage, for what finds focus, tissue or nuclei to
         * @description ## The ground truth of the sample on the stage, for what finds focus, tissue or nuclei to
         *
         *     The ground truth of the sample on the stage, for what finds focus, tissue or nuclei to
         *     be checked against (P3.05a′). On a grid `step` µm apart over `region`, from its least
         *     x and y: the stage's z at which the section's lower face and its middle are in focus,
         *     and how much of each point's column is tissue. And, if `nuclei`, the nuclei whose
         *     centres lie in the region, each with the stage's z at which it is in focus. At most
         *     250,000 points, and the nuclei of about 10 mm². Kept a minute once answered: a large
         *     grid's answer is megabytes.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_simulation_ground_truth_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/simulation/inject": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of inject.
         * @description List all the invocations of inject that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_simulation_inject_get"];
        put?: never;
        /**
         * Shows `imperfection` now, as the device would.
         * @description ## Shows `imperfection` now, as the device would.
         *
         *     Shows `imperfection` now, as the device would.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_simulation_inject_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/simulation/load": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of load.
         * @description List all the invocations of load that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_simulation_load_get"];
        put?: never;
        /**
         * Puts an H&E sample on the stage, grown from `seed`: a section `thickness` µm thick,
         * @description ## Puts an H&E sample on the stage, grown from `seed`: a section `thickness` µm thick,
         *
         *     Puts an H&E sample on the stage, grown from `seed`: a section `thickness` µm thick,
         *     3 to 5, folded in places if `folds`, its lower face `surface` if given, else the
         *     simulator's truths' (P3.05a), in `pieces` if given, else over the whole slide (P3.09b″).
         *     The camera sees it from its next frame.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_simulation_load_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/simulation/load_target": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of load_target.
         * @description List all the invocations of load_target that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_simulation_load_target_get"];
        put?: never;
        /**
         * Puts a calibration target on the stage in the sample's place (P1.18a): a stage
         * @description ## Puts a calibration target on the stage in the sample's place (P1.18a): a stage
         *
         *     Puts a calibration target on the stage in the sample's place (P1.18a): a stage
         *     micrometer, or the colour chart, centred at (`x`, `y`) on the slide, µm, or under the
         *     objective when not given. The camera sees it from its next frame.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_simulation_load_target_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/simulation/sample": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * The sample on the stage: its seed and section, or `null` with no slide.
         * @description ## The sample on the stage: its seed and section, or `null` with no slide.
         *
         *     The sample on the stage: its seed and section, or `null` with no slide.
         */
        get: operations["get_property_simulation_sample_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/simulation/target": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * The calibration target on the stage in the sample's place, or `null` (P1.18a).
         * @description ## The calibration target on the stage in the sample's place, or `null` (P1.18a).
         *
         *     The calibration target on the stage in the sample's place, or `null` (P1.18a).
         */
        get: operations["get_property_simulation_target_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/simulation/truths": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * What the simulator truly does, for calibration to be checked against: the camera's
         * @description ## What the simulator truly does, for calibration to be checked against: the camera's
         *
         *     What the simulator truly does, for calibration to be checked against: the camera's
         *     rotation, each objective's true magnification and pixel, the sensor's fixed pattern
         *     and crosstalk, and the targets' layouts and values (P1.18a). Refused, saying why, when
         *     the camera isn't the simulator's (P5.01a): they are its truths.
         */
        get: operations["get_property_simulation_truths_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/simulation/unload": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of unload.
         * @description List all the invocations of unload that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_simulation_unload_get"];
        put?: never;
        /**
         * Takes the slide off the stage: the camera sees the light alone.
         * @description ## Takes the slide off the stage: the camera sees the light alone.
         *
         *     Takes the slide off the stage: the camera sees the light alone.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_simulation_unload_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/simulation/properties": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Read All Properties
         * @description Every property of `simulation` (`readallproperties`), or their changes (`observeallproperties`).
         */
        get: operations["read_all_properties_simulation_properties_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/simulation/actions": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Query All Actions
         * @description The invocations of each action of `simulation`, newest first (`queryallactions`).
         */
        get: operations["query_all_actions_simulation_actions_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/simulation/": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Thing Description
         * @description The W3C Thing Description of `simulation`: its properties, actions and events, and how to use them.
         */
        get: operations["things_simulation_simulation__get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/camera/balance_for_light": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of balance_for_light.
         * @description List all the invocations of balance_for_light that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_camera_balance_for_light_get"];
        put?: never;
        /**
         * Balances the white for the light's colour temperature as it is now, as the camera
         * @description ## Balances the white for the light's colour temperature as it is now, as the camera
         *
         *     Balances the white for the light's colour temperature as it is now, as the camera
         *     starts when no balance was saved, and saves it: the Settings tab's reset of the
         *     balance (P4.11a′). On a camera that isn't the simulator's, 1, 1, 1 (P5.03c″).
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_camera_balance_for_light_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/camera/binning": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Its binning, on top of the mode's.
         * @description ## Its binning, on top of the mode's.
         *
         *     Its binning, on top of the mode's.
         */
        get: operations["get_property_camera_binning_get"];
        /**
         * Set Its binning, on top of the mode's.
         * @description ## Its binning, on top of the mode's.
         *
         *     Its binning, on top of the mode's.
         */
        put: operations["set_property_camera_binning_put"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/camera/bit_depth": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * The bits each sample carries: 12 or 16 in 16-bit words, or 8.
         * @description ## The bits each sample carries: 12 or 16 in 16-bit words, or 8.
         *
         *     The bits each sample carries: 12 or 16 in 16-bit words, or 8.
         */
        get: operations["get_property_camera_bit_depth_get"];
        /**
         * Set The bits each sample carries: 12 or 16 in 16-bit words, or 8.
         * @description ## The bits each sample carries: 12 or 16 in 16-bit words, or 8.
         *
         *     The bits each sample carries: 12 or 16 in 16-bit words, or 8.
         */
        put: operations["set_property_camera_bit_depth_put"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/camera/capabilities": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * What the camera can do: its modes and their bit depths and rates, exposures, gains,
         * @description ## What the camera can do: its modes and their bit depths and rates, exposures, gains,
         *
         *     What the camera can do: its modes and their bit depths and rates, exposures, gains,
         *     binnings, ROIs and triggers.
         */
        get: operations["get_property_camera_capabilities_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/camera/config": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * How it is set, all at once.
         * @description ## How it is set, all at once.
         *
         *     How it is set, all at once.
         */
        get: operations["get_property_camera_config_get"];
        /**
         * Set How it is set, all at once.
         * @description ## How it is set, all at once.
         *
         *     How it is set, all at once.
         */
        put: operations["set_property_camera_config_put"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/camera/configured": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * The configuration as the camera last took it, whoever set it.
         * @description ## The configuration as the camera last took it, whoever set it.
         *
         *     This Thing, a scan, a capture or a workflow may have set it. Observe it to follow the
         *     camera's settings; write `config` or one of its parts to change them.
         */
        get: operations["get_property_camera_configured_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/camera/disconnected": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Since when the camera has been disconnected, and why; none while it is there. Its
         * @description ## Since when the camera has been disconnected, and why; none while it is there. Its
         *
         *     Since when the camera has been disconnected, and why; none while it is there. Its
         *     driver opens it again once it is back, and streams again if it streamed (P5.03c″).
         */
        get: operations["get_property_camera_disconnected_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/camera/exposure": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Its exposure, ms.
         * @description ## Its exposure, ms.
         *
         *     Its exposure, ms.
         */
        get: operations["get_property_camera_exposure_get"];
        /**
         * Set Its exposure, ms.
         * @description ## Its exposure, ms.
         *
         *     Its exposure, ms.
         */
        put: operations["set_property_camera_exposure_put"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/camera/frames": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * The frames the stream has delivered, and dropped, since it started.
         * @description ## The frames the stream has delivered, and dropped, since it started.
         *
         *     The frames the stream has delivered, and dropped, since it started.
         */
        get: operations["get_property_camera_frames_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/camera/gain": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Its gain.
         * @description ## Its gain.
         *
         *     Its gain.
         */
        get: operations["get_property_camera_gain_get"];
        /**
         * Set Its gain.
         * @description ## Its gain.
         *
         *     Its gain.
         */
        put: operations["set_property_camera_gain_put"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/camera/last_frame": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * The last frame's metadata: its number, times, settings, and where the stage was.
         * @description ## The last frame's metadata: its number, times, settings, and where the stage was.
         *
         *     The last frame's metadata: its number, times, settings, and where the stage was.
         */
        get: operations["get_property_camera_last_frame_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/camera/mode": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Its readout mode, by number.
         * @description ## Its readout mode, by number.
         *
         *     Its readout mode, by number.
         */
        get: operations["get_property_camera_mode_get"];
        /**
         * Set Its readout mode, by number.
         * @description ## Its readout mode, by number.
         *
         *     Its readout mode, by number.
         */
        put: operations["set_property_camera_mode_put"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/camera/pixel_format": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * The frames' pixel format, as the configuration makes it.
         * @description ## The frames' pixel format, as the configuration makes it.
         *
         *     The frames' pixel format, as the configuration makes it.
         */
        get: operations["get_property_camera_pixel_format_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/camera/roi": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * The region read out, or `null` for the whole sensor.
         * @description ## The region read out, or `null` for the whole sensor.
         *
         *     The region read out, or `null` for the whole sensor.
         */
        get: operations["get_property_camera_roi_get"];
        /**
         * Set The region read out, or `null` for the whole sensor.
         * @description ## The region read out, or `null` for the whole sensor.
         *
         *     The region read out, or `null` for the whole sensor.
         */
        put: operations["set_property_camera_roi_put"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/camera/start_streaming": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of start_streaming.
         * @description List all the invocations of start_streaming that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_camera_start_streaming_get"];
        put?: never;
        /**
         * Starts the stream into the frame bus: `frames` and `last_frame` follow it. Refused if
         * @description ## Starts the stream into the frame bus: `frames` and `last_frame` follow it. Refused if
         *
         *     Starts the stream into the frame bus: `frames` and `last_frame` follow it. Refused if
         *     it runs.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_camera_start_streaming_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/camera/stop_streaming": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of stop_streaming.
         * @description List all the invocations of stop_streaming that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_camera_stop_streaming_get"];
        put?: never;
        /**
         * Stops the stream: no frame comes after it ends.
         * @description ## Stops the stream: no frame comes after it ends.
         *
         *     Stops the stream: no frame comes after it ends.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_camera_stop_streaming_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/camera/streaming": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Whether the camera is streaming.
         * @description ## Whether the camera is streaming.
         *
         *     Whether the camera is streaming.
         */
        get: operations["get_property_camera_streaming_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/camera/white_balance": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * The white balance the preview applies: red's, green's and blue's gains. It starts
         * @description ## The white balance the preview applies: red's, green's and blue's gains. It starts
         *
         *     The white balance the preview applies: red's, green's and blue's gains. It starts
         *     balanced for the virtual light's colour temperature, unless one was saved;
         *     `balance_for_light` balances it for the light again. Its reset is no balance, 1, 1, 1,
         *     until the next start balances it. A camera that isn't the simulator's starts, and is
         *     balanced for the light, at 1, 1, 1: the simulator's model isn't its (P5.03c″).
         */
        get: operations["get_property_camera_white_balance_get"];
        /**
         * Set The white balance the preview applies: red's, green's and blue's gains. It starts
         * @description ## The white balance the preview applies: red's, green's and blue's gains. It starts
         *
         *     The white balance the preview applies: red's, green's and blue's gains. It starts
         *     balanced for the virtual light's colour temperature, unless one was saved;
         *     `balance_for_light` balances it for the light again. Its reset is no balance, 1, 1, 1,
         *     until the next start balances it. A camera that isn't the simulator's starts, and is
         *     balanced for the light, at 1, 1, 1: the simulator's model isn't its (P5.03c″).
         */
        put: operations["set_property_camera_white_balance_put"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/camera/white_balance/reset": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /**
         * Reset The white balance the preview applies: red's, green's and blue's gains. It starts.
         * @description ## Reset The white balance the preview applies: red's, green's and blue's gains. It starts
         *
         *     Resets the property to its default value, which the Thing Description gives.
         */
        post: operations["reset_camera_white_balance_reset_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/camera/properties": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Read All Properties
         * @description Every property of `camera` (`readallproperties`), or their changes (`observeallproperties`).
         */
        get: operations["read_all_properties_camera_properties_get"];
        /**
         * Write Multiple Properties
         * @description Writes several properties of `camera` (`writemultipleproperties`): nothing is written unless every value is valid.
         */
        put: operations["write_multiple_properties_camera_properties_put"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/camera/actions": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Query All Actions
         * @description The invocations of each action of `camera`, newest first (`queryallactions`).
         */
        get: operations["query_all_actions_camera_actions_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/camera/": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Thing Description
         * @description The W3C Thing Description of `camera`: its properties, actions and events, and how to use them.
         */
        get: operations["things_camera_camera__get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/stage/alarm": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Why the stage is in alarm, as it said, while it is; `null` when it isn't.
         * @description ## Why the stage is in alarm, as it said, while it is; `null` when it isn't.
         *
         *     Why the stage is in alarm, as it said, while it is; `null` when it isn't.
         */
        get: operations["get_property_stage_alarm_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/stage/capabilities": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * What the stage can do: its axes, their travel and fastest speeds, its resolution.
         * @description ## What the stage can do: its axes, their travel and fastest speeds, its resolution.
         *
         *     What the stage can do: its axes, their travel and fastest speeds, its resolution.
         */
        get: operations["get_property_stage_capabilities_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/stage/halt": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of halt.
         * @description List all the invocations of halt that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_stage_halt_get"];
        put?: never;
        /**
         * Stops whatever the stage is doing: its reading once it is still. Never refused.
         * @description ## Stops whatever the stage is doing: its reading once it is still. Never refused.
         *
         *     The hardware jobs, the one running and those waiting, are cancelled, as their next step
         *     would move it again. (`stop` is the Thing's own, for the server to stop it.)
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_stage_halt_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/stage/home": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of home.
         * @description List all the invocations of home that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_stage_home_get"];
        put?: never;
        /**
         * Homes the stage, which clears an alarm, and ends when it is home: its reading then.
         * @description ## Homes the stage, which clears an alarm, and ends when it is home: its reading then.
         *
         *     Homes the stage, which clears an alarm, and ends when it is home: its reading then.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_stage_home_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/stage/jog": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of jog.
         * @description List all the invocations of jog that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_stage_jog_get"];
        put?: never;
        /**
         * Starts moving along `axis` at `speed` µm/s, below zero to go back, until `stop_jog`,
         * @description ## Starts moving along `axis` at `speed` µm/s, below zero to go back, until `stop_jog`,
         *
         *     Starts moving along `axis` at `speed` µm/s, below zero to go back, until `stop_jog`,
         *     `halt`, the end of the travel, or `hold_ms` without being asked for again. Asked for
         *     again along the same axis at the same speed while it jogs, it goes on, held anew; any
         *     other jog is refused until it stops. It ends once the jog has started.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_stage_jog_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/stage/move_by": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of move_by.
         * @description List all the invocations of move_by that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_stage_move_by_get"];
        put?: never;
        /**
         * Moves by (`dx`, `dy`, `dz`) µm from where the stage is, as `move_to` does.
         * @description ## Moves by (`dx`, `dy`, `dz`) µm from where the stage is, as `move_to` does.
         *
         *     Moves by (`dx`, `dy`, `dz`) µm from where the stage is, as `move_to` does.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_stage_move_by_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/stage/move_to": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of move_to.
         * @description List all the invocations of move_to that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_stage_move_to_get"];
        put?: never;
        /**
         * Moves to (`x`, `y`, `z`) µm at `speed` µm/s, or at the stage's `speed`, and ends when
         * @description ## Moves to (`x`, `y`, `z`) µm at `speed` µm/s, or at the stage's `speed`, and ends when
         *
         *     Moves to (`x`, `y`, `z`) µm at `speed` µm/s, or at the stage's `speed`, and ends when
         *     the stage is still there: its reading then. Cancelling it stops the stage.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_stage_move_to_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/stage/moving": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Whether it is moving: a move, a jog or homing.
         * @description ## Whether it is moving: a move, a jog or homing.
         *
         *     Whether it is moving: a move, a jog or homing.
         */
        get: operations["get_property_stage_moving_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/stage/position": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Where the stage is, µm.
         * @description ## Where the stage is, µm.
         *
         *     Where the stage is, µm.
         */
        get: operations["get_property_stage_position_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/stage/speed": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * The speed of a move that names none, µm/s.
         * @description ## The speed of a move that names none, µm/s.
         *
         *     The speed of a move that names none, µm/s.
         */
        get: operations["get_property_stage_speed_get"];
        /**
         * Set The speed of a move that names none, µm/s.
         * @description ## The speed of a move that names none, µm/s.
         *
         *     The speed of a move that names none, µm/s.
         */
        put: operations["set_property_stage_speed_put"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/stage/speed/reset": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /**
         * Reset The speed of a move that names none, µm/s..
         * @description ## Reset The speed of a move that names none, µm/s.
         *
         *     Resets the property to its default value, which the Thing Description gives.
         */
        post: operations["reset_stage_speed_reset_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/stage/state": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * What it is doing: idle, moving, jogging, homing, or in alarm.
         * @description ## What it is doing: idle, moving, jogging, homing, or in alarm.
         *
         *     What it is doing: idle, moving, jogging, homing, or in alarm.
         */
        get: operations["get_property_stage_state_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/stage/stop_jog": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of stop_jog.
         * @description List all the invocations of stop_jog that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_stage_stop_jog_get"];
        put?: never;
        /**
         * Ends a jog, and ends when the stage is still: its reading then. Never refused.
         * @description ## Ends a jog, and ends when the stage is still: its reading then. Never refused.
         *
         *     Ends a jog, and ends when the stage is still: its reading then. Never refused.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_stage_stop_jog_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/stage/properties": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Read All Properties
         * @description Every property of `stage` (`readallproperties`), or their changes (`observeallproperties`).
         */
        get: operations["read_all_properties_stage_properties_get"];
        /**
         * Write Multiple Properties
         * @description Writes several properties of `stage` (`writemultipleproperties`): nothing is written unless every value is valid.
         */
        put: operations["write_multiple_properties_stage_properties_put"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/stage/actions": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Query All Actions
         * @description The invocations of each action of `stage`, newest first (`queryallactions`).
         */
        get: operations["query_all_actions_stage_actions_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/stage/": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Thing Description
         * @description The W3C Thing Description of `stage`: its properties, actions and events, and how to use them.
         */
        get: operations["things_stage_stage__get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/objective/catalogue": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * The objectives it can take: name, model, magnification, NA, working distance.
         * @description ## The objectives it can take: name, model, magnification, NA, working distance.
         *
         *     The objectives it can take: name, model, magnification, NA, working distance.
         */
        get: operations["get_property_objective_catalogue_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/objective/current": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * The objective fitted, in full, or `null` for none, as the mount last told it, whoever
         * @description ## The objective fitted, in full, or `null` for none, as the mount last told it, whoever
         *
         *     The objective fitted, in full, or `null` for none, as the mount last told it, whoever
         *     said so. Observe it to follow a change; write `fitted` to make one.
         */
        get: operations["get_property_objective_current_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/objective/fitted": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * The objective fitted, by name, or `null` for none.
         * @description ## The objective fitted, by name, or `null` for none.
         *
         *     The objective fitted, by name, or `null` for none.
         */
        get: operations["get_property_objective_fitted_get"];
        /**
         * Set The objective fitted, by name, or `null` for none.
         * @description ## The objective fitted, by name, or `null` for none.
         *
         *     The objective fitted, by name, or `null` for none.
         */
        put: operations["set_property_objective_fitted_put"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/objective/objective": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * The objective fitted, in full, or `null` for none.
         * @description ## The objective fitted, in full, or `null` for none.
         *
         *     The objective fitted, in full, or `null` for none.
         */
        get: operations["get_property_objective_objective_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/objective/remove": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of remove.
         * @description List all the invocations of remove that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_objective_remove_get"];
        put?: never;
        /**
         * Says that no objective is fitted: the camera sees nothing but its own noise. Refused
         * @description ## Says that no objective is fitted: the camera sees nothing but its own noise. Refused
         *
         *     Says that no objective is fitted: the camera sees nothing but its own noise. Refused
         *     while a hardware job runs.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_objective_remove_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/objective/properties": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Read All Properties
         * @description Every property of `objective` (`readallproperties`), or their changes (`observeallproperties`).
         */
        get: operations["read_all_properties_objective_properties_get"];
        /**
         * Write Multiple Properties
         * @description Writes several properties of `objective` (`writemultipleproperties`): nothing is written unless every value is valid.
         */
        put: operations["write_multiple_properties_objective_properties_put"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/objective/actions": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Query All Actions
         * @description The invocations of each action of `objective`, newest first (`queryallactions`).
         */
        get: operations["query_all_actions_objective_actions_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/objective/": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Thing Description
         * @description The W3C Thing Description of `objective`: its properties, actions and events, and how to use them.
         */
        get: operations["things_objective_objective__get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/illumination/capabilities": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * What the light can do: its channels, whether each dims, and its colour temperatures.
         * @description ## What the light can do: its channels, whether each dims, and its colour temperatures.
         *
         *     What the light can do: its channels, whether each dims, and its colour temperatures.
         */
        get: operations["get_property_illumination_capabilities_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/illumination/colour_temperature": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Its colour temperature, K, or `null` for the light's own.
         * @description ## Its colour temperature, K, or `null` for the light's own.
         *
         *     Its colour temperature, K, or `null` for the light's own.
         */
        get: operations["get_property_illumination_colour_temperature_get"];
        /**
         * Set Its colour temperature, K, or `null` for the light's own.
         * @description ## Its colour temperature, K, or `null` for the light's own.
         *
         *     Its colour temperature, K, or `null` for the light's own.
         */
        put: operations["set_property_illumination_colour_temperature_put"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/illumination/intensity": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Its intensity, from 0 to 1.
         * @description ## Its intensity, from 0 to 1.
         *
         *     Its intensity, from 0 to 1.
         */
        get: operations["get_property_illumination_intensity_get"];
        /**
         * Set Its intensity, from 0 to 1.
         * @description ## Its intensity, from 0 to 1.
         *
         *     Its intensity, from 0 to 1.
         */
        put: operations["set_property_illumination_intensity_put"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/illumination/on": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Whether the light is on.
         * @description ## Whether the light is on.
         *
         *     Whether the light is on.
         */
        get: operations["get_property_illumination_on_get"];
        /**
         * Set Whether the light is on.
         * @description ## Whether the light is on.
         *
         *     Whether the light is on.
         */
        put: operations["set_property_illumination_on_put"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/illumination/state": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * The light's state, as it last told it, whoever set it. Observe it to follow a change;
         * @description ## The light's state, as it last told it, whoever set it. Observe it to follow a change;
         *
         *     The light's state, as it last told it, whoever set it. Observe it to follow a change;
         *     write `on`, `intensity` or `colour_temperature` to make one.
         */
        get: operations["get_property_illumination_state_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/illumination/properties": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Read All Properties
         * @description Every property of `illumination` (`readallproperties`), or their changes (`observeallproperties`).
         */
        get: operations["read_all_properties_illumination_properties_get"];
        /**
         * Write Multiple Properties
         * @description Writes several properties of `illumination` (`writemultipleproperties`): nothing is written unless every value is valid.
         */
        put: operations["write_multiple_properties_illumination_properties_put"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/illumination/": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Thing Description
         * @description The W3C Thing Description of `illumination`: its properties, actions and events, and how to use them.
         */
        get: operations["things_illumination_illumination__get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/preview/defaults": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * What a client's preview starts from, and takes for what its state leaves out: the
         * @description ## What a client's preview starts from, and takes for what its state leaves out: the
         *
         *     What a client's preview starts from, and takes for what its state leaves out: the
         *     viewport, the region, the quality and the most frames a second. The white balance is
         *     the camera's.
         */
        get: operations["get_property_preview_defaults_get"];
        /**
         * Set What a client's preview starts from, and takes for what its state leaves out: the
         * @description ## What a client's preview starts from, and takes for what its state leaves out: the
         *
         *     What a client's preview starts from, and takes for what its state leaves out: the
         *     viewport, the region, the quality and the most frames a second. The white balance is
         *     the camera's.
         */
        put: operations["set_property_preview_defaults_put"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/preview/defaults/reset": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /**
         * Reset What a client's preview starts from, and takes for what its state leaves out: the.
         * @description ## Reset What a client's preview starts from, and takes for what its state leaves out: the
         *
         *     Resets the property to its default value, which the Thing Description gives.
         */
        post: operations["reset_preview_defaults_reset_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/preview/sessions": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * The previews open: each one's parameters and link, the frames sent, dropped and in
         * @description ## The previews open: each one's parameters and link, the frames sent, dropped and in
         *
         *     The previews open: each one's parameters and link, the frames sent, dropped and in
         *     flight, and its latency.
         */
        get: operations["get_property_preview_sessions_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/preview/statistics": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * The live statistics of the camera's latest frame, up to 10 a second while it streams:
         * @description ## The live statistics of the camera's latest frame, up to 10 a second while it streams:
         *
         *     The live statistics of the camera's latest frame, up to 10 a second while it streams:
         *     a histogram for each colour, the saturation mask (48 × 32), profiles through a row and
         *     a column, a region's statistics, and a focus value. `statistics_region` sets the row,
         *     the column and the region, and each set says which they are of.
         */
        get: operations["get_property_preview_statistics_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/preview/statistics_region": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * What the live statistics are worked out over: the region, and the row and column of
         * @description ## What the live statistics are worked out over: the region, and the row and column of
         *
         *     What the live statistics are worked out over: the region, and the row and column of
         *     the profiles, in the frame's pixels.
         */
        get: operations["get_property_preview_statistics_region_get"];
        /**
         * Set What the live statistics are worked out over: the region, and the row and column of
         * @description ## What the live statistics are worked out over: the region, and the row and column of
         *
         *     What the live statistics are worked out over: the region, and the row and column of
         *     the profiles, in the frame's pixels.
         */
        put: operations["set_property_preview_statistics_region_put"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/preview/stream": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Stream
         * @description The live preview: a WebSocket of frames, each a 96-byte header and a JPEG (ADR-0019).
         *     The client sends its whole state as JSON, `{"width", "height", "roi", "quality",
         *     "max_rate", "ack"}`, when it changes and once it has painted each frame, by its
         *     sequence number; no more than two frames go unacknowledged.
         */
        get: operations["stream_preview_stream_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/preview/properties": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Read All Properties
         * @description Every property of `preview` (`readallproperties`), or their changes (`observeallproperties`).
         */
        get: operations["read_all_properties_preview_properties_get"];
        /**
         * Write Multiple Properties
         * @description Writes several properties of `preview` (`writemultipleproperties`): nothing is written unless every value is valid.
         */
        put: operations["write_multiple_properties_preview_properties_put"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/preview/": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Thing Description
         * @description The W3C Thing Description of `preview`: its properties, actions and events, and how to use them.
         */
        get: operations["things_preview_preview__get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/jobs/active": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * The jobs queued and running, oldest first.
         * @description ## The jobs queued and running, oldest first.
         *
         *     The jobs queued and running, oldest first.
         */
        get: operations["get_property_jobs_active_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/jobs/cancel": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of cancel.
         * @description List all the invocations of cancel that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_jobs_cancel_get"];
        put?: never;
        /**
         * Cancels job `id`: one queued ends at once, one running when it next checks.
         * @description ## Cancels job `id`: one queued ends at once, one running when it next checks.
         *
         *     Cancels job `id`: one queued ends at once, one running when it next checks.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_jobs_cancel_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/jobs/changed": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Every change to a job: its state, progress, message or log.
         * @description ## Every change to a job: its state, progress, message or log.
         *
         *     Every change to a job: its state, progress, message or log.
         *
         *     Server-sent events: each event's data, as JSON in a `data:` line, following this schema:
         *
         *     ```json
         *     {
         *       "$ref": "#/components/schemas/jobs_changed_data"
         *     }
         *     ```
         */
        get: operations["subscribe_event_jobs_changed_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/jobs/get": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of get.
         * @description List all the invocations of get that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_jobs_get_get"];
        put?: never;
        /**
         * Job `id`, as it stands, or as it ended.
         * @description ## Job `id`, as it stands, or as it ended.
         *
         *     Job `id`, as it stands, or as it ended.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_jobs_get_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/jobs/list": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of list.
         * @description List all the invocations of list that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_jobs_list_get"];
        put?: never;
        /**
         * The newest jobs, newest first: `limit` of them, 50 when not given.
         * @description ## The newest jobs, newest first: `limit` of them, 50 when not given.
         *
         *     The newest jobs, newest first: `limit` of them, 50 when not given.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_jobs_list_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/jobs/properties": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Read All Properties
         * @description Every property of `jobs` (`readallproperties`), or their changes (`observeallproperties`).
         */
        get: operations["read_all_properties_jobs_properties_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/jobs/actions": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Query All Actions
         * @description The invocations of each action of `jobs`, newest first (`queryallactions`).
         */
        get: operations["query_all_actions_jobs_actions_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/jobs/events": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Subscribe All Events
         * @description Server-sent events: every event of `jobs`, named after it (`subscribeallevents`).
         */
        get: operations["subscribe_all_events_jobs_events_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/jobs/": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Thing Description
         * @description The W3C Thing Description of `jobs`: its properties, actions and events, and how to use them.
         */
        get: operations["things_jobs_jobs__get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/capture/capture": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of capture.
         * @description List all the invocations of capture that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_capture_capture_get"];
        put?: never;
        /**
         * Takes `kind` into a new dataset named `name` in project `project`, as a hardware job
         * @description ## Takes `kind` into a new dataset named `name` in project `project`, as a hardware job
         *
         *     Takes `kind` into a new dataset named `name` in project `project`, as a hardware job
         *     after those before it: the job, which the `jobs` Thing follows and cancels. The camera
         *     is switched from its live mode to `mode` (0, full resolution, when not given) at
         *     `bit_depth` bits (the mode's deepest) and `exposure_ms` (the live view's), and back. A request that
         *     can't be taken, or a project that isn't there, is refused at once. With `straighten`,
         *     off when not given, each frame's rows are moved back from where the microscope's
         *     vibration put them, and the frames as they came go into a second dataset beside it,
         *     `<name> (raw)`.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_capture_capture_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/capture/last": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * The last capture's result: its dataset, the mode switch's times there and back, and
         * @description ## The last capture's result: its dataset, the mode switch's times there and back, and
         *
         *     The last capture's result: its dataset, the mode switch's times there and back, and
         *     the frames a burst lost.
         */
        get: operations["get_property_capture_last_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/capture/properties": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Read All Properties
         * @description Every property of `capture` (`readallproperties`), or their changes (`observeallproperties`).
         */
        get: operations["read_all_properties_capture_properties_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/capture/actions": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Query All Actions
         * @description The invocations of each action of `capture`, newest first (`queryallactions`).
         */
        get: operations["query_all_actions_capture_actions_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/capture/": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Thing Description
         * @description The W3C Thing Description of `capture`: its properties, actions and events, and how to use them.
         */
        get: operations["things_capture_capture__get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/datasets/artifacts": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of artifacts.
         * @description List all the invocations of artifacts that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_datasets_artifacts_get"];
        put?: never;
        /**
         * Dataset `id`'s artifacts, or a result's, the oldest first: each with what made it, what it
         * @description ## Dataset `id`'s artifacts, or a result's, the oldest first: each with what made it, what it
         *
         *     Dataset `id`'s artifacts, or a result's, the oldest first: each with what made it, what it
         *     holds, and the paths to download its files.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_datasets_artifacts_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/datasets/changed": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Every change to what the store has: a project or a dataset made, renamed or deleted, or a
         * @description ## Every change to what the store has: a project or a dataset made, renamed or deleted, or a
         *
         *     Every change to what the store has: a project or a dataset made, renamed or deleted, or a
         *     dataset's files added to. It says what to read again.
         *
         *     Server-sent events: each event's data, as JSON in a `data:` line, following this schema:
         *
         *     ```json
         *     {
         *       "$ref": "#/components/schemas/datasets_changed_data"
         *     }
         *     ```
         */
        get: operations["subscribe_event_datasets_changed_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/datasets/create_project": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of create_project.
         * @description List all the invocations of create_project that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_datasets_create_project_get"];
        put?: never;
        /**
         * A new project named `name`, and its folder: 1 to 64 letters, digits, spaces, dots,
         * @description ## A new project named `name`, and its folder: 1 to 64 letters, digits, spaces, dots,
         *
         *     A new project named `name`, and its folder: 1 to 64 letters, digits, spaces, dots,
         *     dashes or underscores.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_datasets_create_project_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/datasets/delete": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of delete.
         * @description List all the invocations of delete that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_datasets_delete_get"];
        put?: never;
        /**
         * Deletes dataset `id`: its folder, and its place in the index. One being written is
         * @description ## Deletes dataset `id`: its folder, and its place in the index. One being written is
         *
         *     Deletes dataset `id`: its folder, and its place in the index. One being written is
         *     busy.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_datasets_delete_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/datasets/delete_project": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of delete_project.
         * @description List all the invocations of delete_project that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_datasets_delete_project_get"];
        put?: never;
        /**
         * Deletes project `id`, and every dataset in it, with their results. Busy while one of them
         * @description ## Deletes project `id`, and every dataset in it, with their results. Busy while one of them
         *
         *     Deletes project `id`, and every dataset in it, with their results. Busy while one of them
         *     is being written.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_datasets_delete_project_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/datasets/export": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of export.
         * @description List all the invocations of export that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_datasets_export_get"];
        put?: never;
        /**
         * Exports dataset `id`, or a result, as `format` into its folder's `exports/`, as a
         * @description ## Exports dataset `id`, or a result, as `format` into its folder's `exports/`, as a
         *
         *     Exports dataset `id`, or a result, as `format` into its folder's `exports/`, as a
         *     compute job: the job, which the `jobs` Thing follows and cancels, its result the file as
         *     the dataset's files list it and the path to download it. An OME-TIFF holds every frame
         *     or plane, its OME-XML in its first page, BigTIFF past 4 GB; a TIFF or PNG is of
         *     `frame`, 0 when not given. A DZI (P3.03b) is of `artifact`, a pyramid of the dataset's:
         *     a zip of its DZI file and every tile, through `look`, the same bytes as the deep-zoom
         *     route serves. Exporting again replaces the file. Refused at once for a dataset that
         *     isn't there, a frame it hasn't, a DZI without a pyramid of the dataset's, or an artifact
         *     or a look for any other format.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_datasets_export_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/datasets/frames": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of frames.
         * @description List all the invocations of frames that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_datasets_frames_get"];
        put?: never;
        /**
         * Dataset `id`'s frames, `count` of them from `from`, the first 100 when not given, at most
         * @description ## Dataset `id`'s frames, `count` of them from `from`, the first 100 when not given, at most
         *
         *     Dataset `id`'s frames, `count` of them from `from`, the first 100 when not given, at most
         *     1,000: each one's place, name, metadata and values. None past the last.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_datasets_frames_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/datasets/get": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of get.
         * @description List all the invocations of get that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_datasets_get_get"];
        put?: never;
        /**
         * Dataset `id`: it, its files, what it holds and came from, and its thumbnail's path. What
         * @description ## Dataset `id`: it, its files, what it holds and came from, and its thumbnail's path. What
         *
         *     Dataset `id`: it, its files, what it holds and came from, and its thumbnail's path. What
         *     is recorded of each frame is `frames`'s. One being written is busy.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_datasets_get_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/datasets/import": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of import.
         * @description List all the invocations of import that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_datasets_import_get"];
        put?: never;
        /**
         * Imports upload `upload`, a PNG, TIFF or JPEG staged through `POST /api/v1/uploads`, into
         * @description ## Imports upload `upload`, a PNG, TIFF or JPEG staged through `POST /api/v1/uploads`, into
         *
         *     Imports upload `upload`, a PNG, TIFF or JPEG staged through `POST /api/v1/uploads`, into
         *     project `project` as a dataset of kind `import` (P4.08c), named `name`, or its file's
         *     name without its extension: a compute job, whose result is the dataset's id. A TIFF's
         *     pages are its frames. The upload is used up, its file removed when the job ends, however
         *     it ends. Refused at once for a project that isn't there or an upload that isn't, and for
         *     a file that is none of the three, which is removed.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_datasets_import_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/datasets/list": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of list.
         * @description List all the invocations of list that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_datasets_list_get"];
        put?: never;
        /**
         * Project `project`'s complete datasets, the newest first.
         * @description ## Project `project`'s complete datasets, the newest first.
         *
         *     Project `project`'s complete datasets, the newest first.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_datasets_list_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/datasets/projects": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Every project, by name, with how many datasets it has.
         * @description ## Every project, by name, with how many datasets it has.
         *
         *     Every project, by name, with how many datasets it has.
         */
        get: operations["get_property_datasets_projects_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/datasets/rename": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of rename.
         * @description List all the invocations of rename that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_datasets_rename_get"];
        put?: never;
        /**
         * Gives dataset `id`, or a result, the name `name`.
         * @description ## Gives dataset `id`, or a result, the name `name`.
         *
         *     Gives dataset `id`, or a result, the name `name`.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_datasets_rename_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/datasets/rename_project": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of rename_project.
         * @description List all the invocations of rename_project that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_datasets_rename_project_get"];
        put?: never;
        /**
         * Gives project `id` the name `name`, as `create_project` takes it, and its folder with it.
         * @description ## Gives project `id` the name `name`, as `create_project` takes it, and its folder with it.
         *
         *     Gives project `id` the name `name`, as `create_project` takes it, and its folder with it.
         *     Busy while a job runs or waits, as it may be reading a file there, or be to write in the
         *     project, by its name.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_datasets_rename_project_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/datasets/properties": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Read All Properties
         * @description Every property of `datasets` (`readallproperties`), or their changes (`observeallproperties`).
         */
        get: operations["read_all_properties_datasets_properties_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/datasets/actions": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Query All Actions
         * @description The invocations of each action of `datasets`, newest first (`queryallactions`).
         */
        get: operations["query_all_actions_datasets_actions_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/datasets/events": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Subscribe All Events
         * @description Server-sent events: every event of `datasets`, named after it (`subscribeallevents`).
         */
        get: operations["subscribe_all_events_datasets_events_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/datasets/": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Thing Description
         * @description The W3C Thing Description of `datasets`: its properties, actions and events, and how to use them.
         */
        get: operations["things_datasets_datasets__get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/autofocus/autofocus": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of autofocus.
         * @description List all the invocations of autofocus that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_autofocus_autofocus_get"];
        put?: never;
        /**
         * Focuses on the sample, as a hardware job after those before it: the job, whose
         * @description ## Focuses on the sample, as a hardware job after those before it: the job, whose
         *
         *     Focuses on the sample, as a hardware job after those before it: the job, whose
         *     result is the focus and its curve. `measure` is normalised variance, and `options`
         *     the search's defaults, when not given. The stage is left at the focus or, with none
         *     found, where it started, and the job fails `not_found`. Refused at once without an
         *     objective fitted, or with options the search can't take.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_autofocus_autofocus_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/autofocus/last": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * The last search's result, a focus found or not: where, why not, and its curve.
         * @description ## The last search's result, a focus found or not: where, why not, and its curve.
         *
         *     The last search's result, a focus found or not: where, why not, and its curve.
         */
        get: operations["get_property_autofocus_last_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/autofocus/properties": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Read All Properties
         * @description Every property of `autofocus` (`readallproperties`), or their changes (`observeallproperties`).
         */
        get: operations["read_all_properties_autofocus_properties_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/autofocus/actions": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Query All Actions
         * @description The invocations of each action of `autofocus`, newest first (`queryallactions`).
         */
        get: operations["query_all_actions_autofocus_actions_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/autofocus/": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Thing Description
         * @description The W3C Thing Description of `autofocus`: its properties, actions and events, and how to use them.
         */
        get: operations["things_autofocus_autofocus__get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/scan/last": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * The last scan's result: its dataset, plan, tiles and time.
         * @description ## The last scan's result: its dataset, plan, tiles and time.
         *
         *     The last scan's result: its dataset, plan, tiles and time.
         */
        get: operations["get_property_scan_last_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/scan/pause": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of pause.
         * @description List all the invocations of pause that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_scan_pause_get"];
        put?: never;
        /**
         * Pauses the running scan at its next position, the camera kept in its capture mode; a
         * @description ## Pauses the running scan at its next position, the camera kept in its capture mode; a
         *
         *     Pauses the running scan at its next position, the camera kept in its capture mode; a
         *     `progress` event says when it holds. Refused when no scan runs.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_scan_pause_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/scan/plan": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * The running scan's plan (P4.07b): its positions in their order, which `running`'s `tile`
         * @description ## The running scan's plan (P4.07b): its positions in their order, which `running`'s `tile`
         *
         *     The running scan's plan (P4.07b): its positions in their order, which `running`'s `tile`
         *     counts in, so a page opened in the middle of a scan can draw it; `null` when none runs.
         */
        get: operations["get_property_scan_plan_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/scan/preview": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of preview.
         * @description List all the invocations of preview that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_scan_preview_get"];
        put?: never;
        /**
         * The plan a scan of `pattern` makes from where the stage is: its positions, its grid,
         * @description ## The plan a scan of `pattern` makes from where the stage is: its positions, its grid,
         *
         *     The plan a scan of `pattern` makes from where the stage is: its positions, its grid,
         *     the field of view, and its estimated time and what that is made of. Nothing moves. The
         *     rest as `scan` takes them. Refused without an objective fitted, or with a request a
         *     scan can't take.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_scan_preview_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/scan/progress": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * The running scan's every step: each tile, each autofocus's, a pause, and the end.
         * @description ## The running scan's every step: each tile, each autofocus's, a pause, and the end.
         *
         *     The running scan's every step: each tile, each autofocus's, a pause, and the end.
         *
         *     Server-sent events: each event's data, as JSON in a `data:` line, following this schema:
         *
         *     ```json
         *     {
         *       "$ref": "#/components/schemas/scan_progress_data"
         *     }
         *     ```
         */
        get: operations["subscribe_event_scan_progress_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/scan/resume": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of resume.
         * @description List all the invocations of resume that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_scan_resume_get"];
        put?: never;
        /**
         * Resumes the running scan. Refused when none runs.
         * @description ## Resumes the running scan. Refused when none runs.
         *
         *     Resumes the running scan. Refused when none runs.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_scan_resume_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/scan/running": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * The running scan's progress; `null` when none runs.
         * @description ## The running scan's progress; `null` when none runs.
         *
         *     The running scan's progress; `null` when none runs.
         */
        get: operations["get_property_scan_running_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/scan/scan": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of scan.
         * @description List all the invocations of scan that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_scan_scan_get"];
        put?: never;
        /**
         * Scans `pattern` into a new dataset named `name` in project `project`, stop and go, as
         * @description ## Scans `pattern` into a new dataset named `name` in project `project`, stop and go, as
         *
         *     Scans `pattern` into a new dataset named `name` in project `project`, stop and go, as
         *     a hardware job after those before it: the job, which the `jobs` Thing follows and
         *     cancels, its result the dataset, the plan, each tile's positions and the time taken.
         *     A z-scan's dataset is a z-stack. `autofocus` is never when not given, `settle_ms` 50,
         *     `exposure_ms` the live view's, and `write_mb_s`, the disk's throughput the estimate
         *     assumes, 120. With `straighten`, off when not given, each tile's rows are moved back from
         *     where the microscope's vibration put them, by a frame or two more of its field, and the
         *     tiles as they came go into a second dataset, `<name> (raw)`. Refused at once without an objective fitted, with a request a scan can't
         *     take, or with a project that isn't there.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_scan_scan_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/scan/properties": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Read All Properties
         * @description Every property of `scan` (`readallproperties`), or their changes (`observeallproperties`).
         */
        get: operations["read_all_properties_scan_properties_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/scan/actions": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Query All Actions
         * @description The invocations of each action of `scan`, newest first (`queryallactions`).
         */
        get: operations["query_all_actions_scan_actions_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/scan/events": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Subscribe All Events
         * @description Server-sent events: every event of `scan`, named after it (`subscribeallevents`).
         */
        get: operations["subscribe_all_events_scan_events_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/scan/": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Thing Description
         * @description The W3C Thing Description of `scan`: its properties, actions and events, and how to use them.
         */
        get: operations["things_scan_scan__get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/calibration/choose": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of choose.
         * @description List all the invocations of choose that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_calibration_choose_get"];
        put?: never;
        /**
         * Chooses `objective`'s current version, `version`, or its newest again when not
         * @description ## Chooses `objective`'s current version, `version`, or its newest again when not
         *
         *     Chooses `objective`'s current version, `version`, or its newest again when not
         *     given: the set the preview and datasets take from their next frame.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_calibration_choose_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/calibration/colour": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of colour.
         * @description List all the invocations of colour that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_calibration_colour_get"];
        put?: never;
        /**
         * White balance and the colour matrix on the colour chart, centred under the
         * @description ## White balance and the colour matrix on the colour chart, centred under the
         *
         *     White balance and the colour matrix on the colour chart, centred under the
         *     objective, as a hardware job: each patch's middle `measured_um` µm, 100 when not
         *     given, less the current set's dark and divided by its flat. The chart is the
         *     simulator's. Refused at once without an objective fitted; the job fails without a
         *     dark.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_calibration_colour_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/calibration/current": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * The fitted objective's current set: `null` without an objective, or before its first.
         * @description ## The fitted objective's current set: `null` without an objective, or before its first.
         *
         *     The fitted objective's current set: `null` without an objective, or before its first.
         */
        get: operations["get_property_calibration_current_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/calibration/dark": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of dark.
         * @description List all the invocations of dark that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_calibration_dark_get"];
        put?: never;
        /**
         * Master darks, as a hardware job: `frames` frames with the light off, 16 when not
         * @description ## Master darks, as a hardware job: `frames` frames with the light off, 16 when not
         *
         *     Master darks, as a hardware job: `frames` frames with the light off, 16 when not
         *     given, in each of `configurations`, or in the live view's configuration and in each
         *     of the camera's modes at its deepest bits, so that a workflow's frame, binned or not,
         *     has its dark (P3.09a, P5.04a). A light set by hand is only told: each configuration's
         *     first frame is refused if it is lit (Q104). Its result, the next version and what the
         *     dark found. Refused at once without an objective fitted.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_calibration_dark_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/calibration/flat": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of flat.
         * @description List all the invocations of flat that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_calibration_flat_get"];
        put?: never;
        /**
         * A master flat on the blank field, as a hardware job: `frames` frames, 16 when not
         * @description ## A master flat on the blank field, as a hardware job: `frames` frames, 16 when not
         *
         *     A master flat on the blank field, as a hardware job: `frames` frames, 16 when not
         *     given, `defocus` depths of field above focus, 3 when not given, less the current
         *     set's dark, at two places, dust that moved with the slide left out (P5.04a). `places`:
         *     the stage moving the slide between them, where it does; otherwise the first place,
         *     kept, and then, the slide moved by hand, the second, which makes the master. Refused at
         *     once without an objective fitted, and for a second place without a first; the job
         *     fails without a dark for the live view.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_calibration_flat_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/calibration/pixel_size": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of pixel_size.
         * @description List all the invocations of pixel_size that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_calibration_pixel_size_get"];
        put?: never;
        /**
         * The pixel's size, as a hardware job. Given `pitch_um`, the side of one of a
         * @description ## The pixel's size, as a hardware job. Given `pitch_um`, the side of one of a
         *
         *     The pixel's size, as a hardware job. Given `pitch_um`, the side of one of a
         *     checkerboard's squares, on that checkerboard, in focus and filling the field, from one
         *     frame, without moves (P5.04b): the camera's rotation against the stage is then not
         *     measured, its angle 0 and its affine the pixel's. Otherwise with the camera's rotation,
         *     on a sample with texture, in focus, by moves of `distance_um`, a quarter of the field
         *     when not given. Refused at once without an objective fitted, and without `pitch_um`
         *     where the stage doesn't move the slide the camera sees.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_calibration_pixel_size_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/calibration/sets": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Every objective's calibration versions, oldest first.
         * @description ## Every objective's calibration versions, oldest first.
         *
         *     Every objective's calibration versions, oldest first.
         */
        get: operations["get_property_calibration_sets_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/calibration/steps": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * The steps a calibration wizard follows, in order (for M4): each with what to load and
         * @description ## The steps a calibration wizard follows, in order (for M4): each with what to load and
         *
         *     The steps a calibration wizard follows, in order (for M4): each with what to load and
         *     do first, the action it runs, and whether the fitted objective's current set has its
         *     part.
         */
        get: operations["get_property_calibration_steps_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/calibration/properties": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Read All Properties
         * @description Every property of `calibration` (`readallproperties`), or their changes (`observeallproperties`).
         */
        get: operations["read_all_properties_calibration_properties_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/calibration/actions": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Query All Actions
         * @description The invocations of each action of `calibration`, newest first (`queryallactions`).
         */
        get: operations["query_all_actions_calibration_actions_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/calibration/": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Thing Description
         * @description The W3C Thing Description of `calibration`: its properties, actions and events, and how to use them.
         */
        get: operations["things_calibration_calibration__get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/pipeline/catalogue": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * The nodes: each one's id, version, summary, ports, parameters' schema, backends, how
         * @description ## The nodes: each one's id, version, summary, ports, parameters' schema, backends, how
         *
         *     The nodes: each one's id, version, summary, ports, parameters' schema, backends, how
         *     far it reaches, and whether it keeps state.
         */
        get: operations["get_property_pipeline_catalogue_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/pipeline/check": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of check.
         * @description List all the invocations of check that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_pipeline_check_get"];
        put?: never;
        /**
         * `recipe`'s problems, all at once, each where it is, in words and by structure, and what
         * @description ## `recipe`'s problems, all at once, each where it is, in words and by structure, and what
         *
         *     `recipe`'s problems, all at once, each where it is, in words and by structure, and what
         *     is wrong: none for a recipe that runs.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_pipeline_check_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/pipeline/delete_recipe": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of delete_recipe.
         * @description List all the invocations of delete_recipe that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_pipeline_delete_recipe_get"];
        put?: never;
        /**
         * Deletes saved recipe `name`. Refused for one of Tetera's own.
         * @description ## Deletes saved recipe `name`. Refused for one of Tetera's own.
         *
         *     Deletes saved recipe `name`. Refused for one of Tetera's own.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_pipeline_delete_recipe_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/pipeline/get_recipe": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of get_recipe.
         * @description List all the invocations of get_recipe that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_pipeline_get_recipe_get"];
        put?: never;
        /**
         * Recipe `name`: one of Tetera's own, or a saved one.
         * @description ## Recipe `name`: one of Tetera's own, or a saved one.
         *
         *     Recipe `name`: one of Tetera's own, or a saved one.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_pipeline_get_recipe_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/pipeline/recipes": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * The recipes: Tetera's own, read only, then those saved, each by name.
         * @description ## The recipes: Tetera's own, read only, then those saved, each by name.
         *
         *     The recipes: Tetera's own, read only, then those saved, each by name.
         */
        get: operations["get_property_pipeline_recipes_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/pipeline/results": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of results.
         * @description List all the invocations of results that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_pipeline_results_get"];
        put?: never;
        /**
         * Dataset `dataset`'s results, the newest first: each with the output it holds and its
         * @description ## Dataset `dataset`'s results, the newest first: each with the output it holds and its
         *
         *     Dataset `dataset`'s results, the newest first: each with the output it holds and its
         *     provenance.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_pipeline_results_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/pipeline/run": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of run.
         * @description List all the invocations of run that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_pipeline_run_get"];
        put?: never;
        /**
         * Runs recipe `recipe`, by name, on dataset `dataset`, as a compute job: the job, which
         * @description ## Runs recipe `recipe`, by name, on dataset `dataset`, as a compute job: the job, which
         *
         *     Runs recipe `recipe`, by name, on dataset `dataset`, as a compute job: the job, which
         *     the `jobs` Thing follows and cancels, its result the batch's: its results, whether
         *     they were there already, their provenance, the frames and the time. In tiles of
         *     `tile`, 1,024 × 1,024 when not given, or whole frames with `whole`; `frames` names the
         *     recipe's input for the frames when it has several; `colour` is `calibration` when not
         *     given. Refused at once for a dataset or recipe that isn't there, a result, a recipe with
         *     problems, or one the batch can't run on the dataset.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_pipeline_run_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/pipeline/save_recipe": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of save_recipe.
         * @description List all the invocations of save_recipe that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_pipeline_save_recipe_get"];
        put?: never;
        /**
         * Saves `recipe` under its name, or changes the saved one of that name, keeping when it
         * @description ## Saves `recipe` under its name, or changes the saved one of that name, keeping when it
         *
         *     Saves `recipe` under its name, or changes the saved one of that name, keeping when it
         *     was first saved. Refused with each of its problems, or under the name of one of
         *     Tetera's own.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_pipeline_save_recipe_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/pipeline/properties": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Read All Properties
         * @description Every property of `pipeline` (`readallproperties`), or their changes (`observeallproperties`).
         */
        get: operations["read_all_properties_pipeline_properties_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/pipeline/actions": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Query All Actions
         * @description The invocations of each action of `pipeline`, newest first (`queryallactions`).
         */
        get: operations["query_all_actions_pipeline_actions_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/pipeline/": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Thing Description
         * @description The W3C Thing Description of `pipeline`: its properties, actions and events, and how to use them.
         */
        get: operations["things_pipeline_pipeline__get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/status/changed": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * The status, each time its roll-up or a subsystem's level changes.
         * @description ## The status, each time its roll-up or a subsystem's level changes.
         *
         *     The status, each time its roll-up or a subsystem's level changes.
         *
         *     Server-sent events: each event's data, as JSON in a `data:` line, following this schema:
         *
         *     ```json
         *     {
         *       "$ref": "#/components/schemas/status_changed_data"
         *     }
         *     ```
         */
        get: operations["subscribe_event_status_changed_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/status/status": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Each subsystem's health, and the roll-up, the worst of them: read each second.
         * @description ## Each subsystem's health, and the roll-up, the worst of them: read each second.
         *
         *     Each subsystem's health, and the roll-up, the worst of them: read each second.
         */
        get: operations["get_property_status_status_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/status/properties": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Read All Properties
         * @description Every property of `status` (`readallproperties`), or their changes (`observeallproperties`).
         */
        get: operations["read_all_properties_status_properties_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/status/events": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Subscribe All Events
         * @description Server-sent events: every event of `status`, named after it (`subscribeallevents`).
         */
        get: operations["subscribe_all_events_status_events_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/status/": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Thing Description
         * @description The W3C Thing Description of `status`: its properties, actions and events, and how to use them.
         */
        get: operations["things_status_status__get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/logs/files": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * The log's files, the current one first, then the rotated ones, newest first: each one's
         * @description ## The log's files, the current one first, then the rotated ones, newest first: each one's
         *
         *     The log's files, the current one first, then the rotated ones, newest first: each one's
         *     name, size and when it was last written. `/api/v1/logs/files/{name}` downloads one.
         */
        get: operations["get_property_logs_files_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/logs/filter": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * The filter in force, as `RUST_LOG` takes it; the `settings` Thing changes it.
         * @description ## The filter in force, as `RUST_LOG` takes it; the `settings` Thing changes it.
         *
         *     The filter in force, as `RUST_LOG` takes it; the `settings` Thing changes it.
         */
        get: operations["get_property_logs_filter_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/logs/record": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Each new record, as it comes: the live tail.
         * @description ## Each new record, as it comes: the live tail.
         *
         *     Each new record, as it comes: the live tail.
         *
         *     Server-sent events: each event's data, as JSON in a `data:` line, following this schema:
         *
         *     ```json
         *     {
         *       "$ref": "#/components/schemas/logs_record_data"
         *     }
         *     ```
         */
        get: operations["subscribe_event_logs_record_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/logs/ring": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * The ring: the records it holds at most and now, those pushed out, and the newest's
         * @description ## The ring: the records it holds at most and now, those pushed out, and the newest's
         *
         *     The ring: the records it holds at most and now, those pushed out, and the newest's
         *     number.
         */
        get: operations["get_property_logs_ring_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/logs/search": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of search.
         * @description List all the invocations of search that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_logs_search_get"];
        put?: never;
        /**
         * The records in the ring that match, oldest first: at `level` or above, from `target` or
         * @description ## The records in the ring that match, oldest first: at `level` or above, from `target` or
         *
         *     The records in the ring that match, oldest first: at `level` or above, from `target` or
         *     a module inside it, between `since` and `until`, with `text` in the message or a field,
         *     whatever its case; the newest `limit` of them, 200 when not given. Each part left out
         *     matches every record. With `after_seq`, those after record `after_seq` instead, and the
         *     oldest `limit` of them: a gap in a tail filled, and asked again after the last while
         *     there are more (P4.11c).
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_logs_search_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/logs/properties": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Read All Properties
         * @description Every property of `logs` (`readallproperties`), or their changes (`observeallproperties`).
         */
        get: operations["read_all_properties_logs_properties_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/logs/actions": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Query All Actions
         * @description The invocations of each action of `logs`, newest first (`queryallactions`).
         */
        get: operations["query_all_actions_logs_actions_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/logs/events": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Subscribe All Events
         * @description Server-sent events: every event of `logs`, named after it (`subscribeallevents`).
         */
        get: operations["subscribe_all_events_logs_events_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/logs/": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Thing Description
         * @description The W3C Thing Description of `logs`: its properties, actions and events, and how to use them.
         */
        get: operations["things_logs_logs__get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/settings/changed": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Each change to the settings: the settings as they are now.
         * @description ## Each change to the settings: the settings as they are now.
         *
         *     Each change to the settings: the settings as they are now.
         *
         *     Server-sent events: each event's data, as JSON in a `data:` line, following this schema:
         *
         *     ```json
         *     {
         *       "$ref": "#/components/schemas/settings_changed_data"
         *     }
         *     ```
         */
        get: operations["subscribe_event_settings_changed_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/settings/set_log_filter": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of set_log_filter.
         * @description List all the invocations of set_log_filter that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_settings_set_log_filter_get"];
        put?: never;
        /**
         * Sets the log filter, as `RUST_LOG` takes it, such as `info,tetera_api=debug`, or `null`
         * @description ## Sets the log filter, as `RUST_LOG` takes it, such as `info,tetera_api=debug`, or `null`
         *
         *     Sets the log filter, as `RUST_LOG` takes it, such as `info,tetera_api=debug`, or `null`
         *     for the configuration's: in force at once, and kept. Refused if it isn't one.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_settings_set_log_filter_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/settings/set_roots": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of set_roots.
         * @description List all the invocations of set_roots that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_settings_set_roots_get"];
        put?: never;
        /**
         * Sets the data root, the scratch root, or both, each absolute, or `null` for the
         * @description ## Sets the data root, the scratch root, or both, each absolute, or `null` for the
         *
         *     Sets the data root, the scratch root, or both, each absolute, or `null` for the
         *     configuration's; a root left out is left as it is. Kept, and taken at the next start.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_settings_set_roots_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/settings/settings": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * The settings as kept, the file they are in, the log filter in force and the
         * @description ## The settings as kept, the file they are in, the log filter in force and the
         *
         *     The settings as kept, the file they are in, the log filter in force and the
         *     configuration's, the roots the server runs with, and every change that waits for the
         *     next start, with its reason.
         */
        get: operations["get_property_settings_settings_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/settings/properties": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Read All Properties
         * @description Every property of `settings` (`readallproperties`), or their changes (`observeallproperties`).
         */
        get: operations["read_all_properties_settings_properties_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/settings/actions": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Query All Actions
         * @description The invocations of each action of `settings`, newest first (`queryallactions`).
         */
        get: operations["query_all_actions_settings_actions_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/settings/events": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Subscribe All Events
         * @description Server-sent events: every event of `settings`, named after it (`subscribeallevents`).
         */
        get: operations["subscribe_all_events_settings_events_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/settings/": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Thing Description
         * @description The W3C Thing Description of `settings`: its properties, actions and events, and how to use them.
         */
        get: operations["things_settings_settings__get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/power/actions": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Query All Actions
         * @description The invocations of each action of `power`, newest first (`queryallactions`).
         */
        get: operations["query_all_actions_power_actions_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/power/confirm": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of confirm.
         * @description List all the invocations of confirm that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_power_confirm_get"];
        put?: never;
        /**
         * Confirms the request `token` names, within 30 s of it, once: runs its commands, or for
         * @description ## Confirms the request `token` names, within 30 s of it, once: runs its commands, or for
         *
         *     Confirms the request `token` names, within 30 s of it, once: runs its commands, or for
         *     a dry run logs them. Its outcome: the commands, and each one's output. Refused, the
         *     request taken, if a hardware job is queued or running now, unless the request was forced.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_power_confirm_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/power/request": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of request.
         * @description List all the invocations of request that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_power_request_get"];
        put?: never;
        /**
         * Asks for `action`, `restart_service`, `restart_wsl`, `reboot` or `shutdown`, a dry run
         * @description ## Asks for `action`, `restart_service`, `restart_wsl`, `reboot` or `shutdown`, a dry run
         *
         *     Asks for `action`, `restart_service`, `restart_wsl`, `reboot` or `shutdown`, a dry run
         *     if `dry_run`: the request, its token, the commands it would run, and when it expires.
         *     Nothing runs until `confirm` gives the token back, within 30 s. Refused while a hardware
         *     job is queued or running, naming it, unless `force`.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_power_request_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/power/properties": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Read All Properties
         * @description Every property of `power` (`readallproperties`), or their changes (`observeallproperties`).
         */
        get: operations["read_all_properties_power_properties_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/power/": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Thing Description
         * @description The W3C Thing Description of `power`: its properties, actions and events, and how to use them.
         */
        get: operations["things_power_power__get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/extensions/act": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of act.
         * @description List all the invocations of act that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_extensions_act_get"];
        put?: never;
        /**
         * Presses button `action` of panel `panel` of extension `extension`, its form filled with
         * @description ## Presses button `action` of panel `panel` of extension `extension`, its form filled with
         *
         *     Presses button `action` of panel `panel` of extension `extension`, its form filled with
         *     `values`: the job. A node runs over dataset `dataset`, the one in view, as a compute job:
         *     its result is a batch's, and its artifacts are with the first of its results. A workflow
         *     takes no dataset, and runs as a hardware job. Refused at once with a panel or a button
         *     that isn't there, values that the form can't hold, or what it runs can't run with.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_extensions_act_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/extensions/disable": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of disable.
         * @description List all the invocations of disable that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_extensions_disable_get"];
        put?: never;
        /**
         * Disables extension `id` from the next start: its state.
         * @description ## Disables extension `id` from the next start: its state.
         *
         *     Disables extension `id` from the next start: its state.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_extensions_disable_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/extensions/enable": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of enable.
         * @description List all the invocations of enable that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_extensions_enable_get"];
        put?: never;
        /**
         * Enables extension `id` from the next start, and withdraws a removal asked: its state.
         * @description ## Enables extension `id` from the next start, and withdraws a removal asked: its state.
         *
         *     Enables extension `id` from the next start, and withdraws a removal asked: its state.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_extensions_enable_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/extensions/installed": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Each installed extension as the next start will find it: its state, what its manifest
         * @description ## Each installed extension as the next start will find it: its state, what its manifest
         *
         *     Each installed extension as the next start will find it: its state, what its manifest
         *     says, and what the next start will do with it.
         */
        get: operations["get_property_extensions_installed_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/extensions/panels": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * The panels of the extensions that this start loaded: each one's extension, where it goes,
         * @description ## The panels of the extensions that this start loaded: each one's extension, where it goes,
         *
         *     The panels of the extensions that this start loaded: each one's extension, where it goes,
         *     its form, its buttons, and the artifacts it shows.
         */
        get: operations["get_property_extensions_panels_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/extensions/pending": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * What waits for the next start: each extension whose next start differs from this
         * @description ## What waits for the next start: each extension whose next start differs from this
         *
         *     What waits for the next start: each extension whose next start differs from this
         *     one's. `power`'s `restart_service` is the next start.
         */
        get: operations["get_property_extensions_pending_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/extensions/plan": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * This start's load plan: each extension's version, and whether it loads, is disabled,
         * @description ## This start's load plan: each extension's version, and whether it loads, is disabled,
         *
         *     This start's load plan: each extension's version, and whether it loads, is disabled,
         *     was removed, or failed, and why.
         */
        get: operations["get_property_extensions_plan_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/extensions/remove": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of remove.
         * @description List all the invocations of remove that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_extensions_remove_get"];
        put?: never;
        /**
         * Asks the next start to remove extension `id`: its state. `enable` withdraws it.
         * @description ## Asks the next start to remove extension `id`: its state. `enable` withdraws it.
         *
         *     Asks the next start to remove extension `id`: its state. `enable` withdraws it.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_extensions_remove_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/extensions/properties": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Read All Properties
         * @description Every property of `extensions` (`readallproperties`), or their changes (`observeallproperties`).
         */
        get: operations["read_all_properties_extensions_properties_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/extensions/actions": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Query All Actions
         * @description The invocations of each action of `extensions`, newest first (`queryallactions`).
         */
        get: operations["query_all_actions_extensions_actions_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/extensions/": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Thing Description
         * @description The W3C Thing Description of `extensions`: its properties, actions and events, and how to use them.
         */
        get: operations["things_extensions_extensions__get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/workflows/catalogue": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * The loaded extensions' workflows: each one's id, what it does, its parameters' schema,
         * @description ## The loaded extensions' workflows: each one's id, what it does, its parameters' schema,
         *
         *     The loaded extensions' workflows: each one's id, what it does, its parameters' schema,
         *     and the extension it is from.
         */
        get: operations["get_property_workflows_catalogue_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/workflows/run": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of run.
         * @description List all the invocations of run that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_workflows_run_get"];
        put?: never;
        /**
         * Runs workflow `workflow` with `parameters`, none when not given, as a hardware job after
         * @description ## Runs workflow `workflow` with `parameters`, none when not given, as a hardware job after
         *
         *     Runs workflow `workflow` with `parameters`, none when not given, as a hardware job after
         *     those before it, or, if its extension doesn't have the `instrument` permission, as a
         *     compute job beside them: the job, which the `jobs` Thing follows and cancels, its result
         *     the workflow's, the datasets made and the time taken. Refused at once with a workflow
         *     that isn't there, or with parameters it can't run with. The camera is put back as it was at
         *     the end, whatever happens; the stage and the light stay where the workflow leaves them.
         *     A run that goes on ten seconds after it is cancelled is reported in the job's log if it
         *     is Rust's; a Python one is stopped, and its job's error says so.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_workflows_run_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/workflows/properties": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Read All Properties
         * @description Every property of `workflows` (`readallproperties`), or their changes (`observeallproperties`).
         */
        get: operations["read_all_properties_workflows_properties_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/workflows/actions": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Query All Actions
         * @description The invocations of each action of `workflows`, newest first (`queryallactions`).
         */
        get: operations["query_all_actions_workflows_actions_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/workflows/": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Thing Description
         * @description The W3C Thing Description of `workflows`: its properties, actions and events, and how to use them.
         */
        get: operations["things_workflows_workflows__get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/workspace/annotations": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of annotations.
         * @description List all the invocations of annotations that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_workspace_annotations_get"];
        put?: never;
        /**
         * Dataset `dataset`'s annotations that the user made, by frame: each frame's shapes, in
         * @description ## Dataset `dataset`'s annotations that the user made, by frame: each frame's shapes, in
         *
         *     Dataset `dataset`'s annotations that the user made, by frame: each frame's shapes, in
         *     pixels from its top left corner.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_workspace_annotations_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/workspace/changed": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * A frame's annotations saved or deleted.
         * @description ## A frame's annotations saved or deleted.
         *
         *     A frame's annotations saved or deleted.
         *
         *     Server-sent events: each event's data, as JSON in a `data:` line, following this schema:
         *
         *     ```json
         *     {
         *       "$ref": "#/components/schemas/workspace_changed_data"
         *     }
         *     ```
         */
        get: operations["subscribe_event_workspace_changed_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/workspace/delete_annotations": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of delete_annotations.
         * @description List all the invocations of delete_annotations that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_workspace_delete_annotations_get"];
        put?: never;
        /**
         * Deletes the user's annotations of frame `frame` of dataset `dataset`, and tells of it if
         * @description ## Deletes the user's annotations of frame `frame` of dataset `dataset`, and tells of it if
         *
         *     Deletes the user's annotations of frame `frame` of dataset `dataset`, and tells of it if
         *     there were any: whether there were.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_workspace_delete_annotations_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/workspace/measure": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of measure.
         * @description List all the invocations of measure that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_workspace_measure_get"];
        put?: never;
        /**
         * Each of `shapes` on frame `frame` of dataset `dataset`, measured: its length or perimeter
         * @description ## Each of `shapes` on frame `frame` of dataset `dataset`, measured: its length or perimeter
         *
         *     Each of `shapes` on frame `frame` of dataset `dataset`, measured: its length or perimeter
         *     and its area, in pixels and µm from the dataset's pixel; each channel's intensity over the
         *     pixels it covers of the frame as the viewer shows it; and, given table `table`, an
         *     artifact with `x` and `y` columns in pixels, the count of its points in it. A frame the
         *     dataset hasn't is not found; a shape that isn't within it, or a table that isn't one, is
         *     refused.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_workspace_measure_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/workspace/save_annotations": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of save_annotations.
         * @description List all the invocations of save_annotations that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_workspace_save_annotations_get"];
        put?: never;
        /**
         * Replaces the user's annotations of frame `frame` of dataset `dataset` with `shapes`, and
         * @description ## Replaces the user's annotations of frame `frame` of dataset `dataset` with `shapes`, and
         *
         *     Replaces the user's annotations of frame `frame` of dataset `dataset` with `shapes`, and
         *     tells of it: them, as kept; none if there are no shapes, which deletes the frame's.
         *     A frame the dataset hasn't is not found; a shape that isn't within it is refused.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_workspace_save_annotations_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/workspace/actions": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Query All Actions
         * @description The invocations of each action of `workspace`, newest first (`queryallactions`).
         */
        get: operations["query_all_actions_workspace_actions_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/workspace/events": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Subscribe All Events
         * @description Server-sent events: every event of `workspace`, named after it (`subscribeallevents`).
         */
        get: operations["subscribe_all_events_workspace_events_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/workspace/": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Thing Description
         * @description The W3C Thing Description of `workspace`: its properties, actions and events, and how to use them.
         */
        get: operations["things_workspace_workspace__get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/reports/delete_template": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of delete_template.
         * @description List all the invocations of delete_template that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_reports_delete_template_get"];
        put?: never;
        /**
         * Deletes saved template `name`. Refused for one of Tetera's own.
         * @description ## Deletes saved template `name`. Refused for one of Tetera's own.
         *
         *     Deletes saved template `name`. Refused for one of Tetera's own.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_reports_delete_template_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/reports/get_template": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of get_template.
         * @description List all the invocations of get_template that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_reports_get_template_get"];
        put?: never;
        /**
         * Template `name`: one of Tetera's own, or a saved one.
         * @description ## Template `name`: one of Tetera's own, or a saved one.
         *
         *     Template `name`: one of Tetera's own, or a saved one.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_reports_get_template_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/reports/make": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of make.
         * @description List all the invocations of make that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_reports_make_get"];
        put?: never;
        /**
         * Makes a report of dataset `dataset` from template `template`, by name, as a compute job:
         * @description ## Makes a report of dataset `dataset` from template `template`, by name, as a compute job:
         *
         *     Makes a report of dataset `dataset` from template `template`, by name, as a compute job:
         *     the job, which the `jobs` Thing follows and cancels, its result the report,
         *     `{"artifact": id}`, a `report` artifact holding `report.html`, named by the template's
         *     title. A block whose artifact the dataset hasn't is a line saying so. Cancelled, it
         *     keeps nothing. Refused at once for a template or a dataset that isn't there.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_reports_make_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/reports/save_template": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All invocations of save_template.
         * @description List all the invocations of save_template that the server is keeping, with their times and links.
         */
        get: operations["list_invocations_reports_save_template_get"];
        put?: never;
        /**
         * Saves `template` under its name, or changes the saved one of that name, keeping when it
         * @description ## Saves `template` under its name, or changes the saved one of that name, keeping when it
         *
         *     Saves `template` under its name, or changes the saved one of that name, keeping when it
         *     was first saved. Refused for a block that no dataset could show, text with a brace alone
         *     or a name it isn't filled with, a block that names no artifact, or the name of one of
         *     Tetera's own.
         *
         *     ## Important note
         *
         *     This `POST` request starts an action: the server may carry on after answering. The answer is always a 201 with the invocation, whose `href` can be polled to follow it, and whose `output` link gives the result when it has completed.
         */
        post: operations["start_action_reports_save_template_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/reports/templates": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * The templates: Tetera's own, read only, then those saved, each by name.
         * @description ## The templates: Tetera's own, read only, then those saved, each by name.
         *
         *     The templates: Tetera's own, read only, then those saved, each by name.
         */
        get: operations["get_property_reports_templates_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/reports/properties": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Read All Properties
         * @description Every property of `reports` (`readallproperties`), or their changes (`observeallproperties`).
         */
        get: operations["read_all_properties_reports_properties_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/reports/actions": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Query All Actions
         * @description The invocations of each action of `reports`, newest first (`queryallactions`).
         */
        get: operations["query_all_actions_reports_actions_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/reports/": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Thing Description
         * @description The W3C Thing Description of `reports`: its properties, actions and events, and how to use them.
         */
        get: operations["things_reports_reports__get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
}
export type webhooks = Record<string, never>;
export interface components {
    schemas: {
        /**
         * @description Where an invocation is in its life.
         * @enum {string}
         */
        InvocationStatus: "pending" | "running" | "completed" | "cancelled" | "error";
        /** @description An invocation, as lists show it. */
        InvocationSummary: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
        };
        Invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: unknown;
            output?: unknown | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        /** @description A link: see https://www.w3.org/TR/wot-thing-description11/#link. */
        LinkElement: {
            href: string;
            type?: string | null;
            rel?: string | null;
            anchor?: string | null;
        } & {
            [key: string]: unknown;
        };
        /** @description A message logged during an invocation. */
        LogRecordModel: {
            message: string;
            levelname: string;
            levelno: number;
            lineno: number;
            filename: string;
            /** Format: date-time */
            created: string;
            exception_type?: string | null;
            traceback?: string | null;
        };
        /** @description What went wrong in an invocation (RFC 9457 problem details). */
        ProblemDetails: {
            detail?: string | null;
            type?: string | null;
            status?: number | null;
            title?: string | null;
            instance?: string | null;
        } & {
            [key: string]: unknown;
        };
        HTTPValidationError: {
            detail?: components["schemas"]["ValidationError"][];
        };
        ValidationError: {
            loc: (string | number)[];
            msg: string;
            type: string;
            input?: unknown;
            ctx?: Record<string, never>;
        };
        /** @description A W3C Web of Things Thing Description (TD 1.1). */
        ThingDescription: Record<string, never>;
        /** @description Problem details (RFC 9457). The framework's types are documented at https://github.com/lucaswewa/teta-wot/blob/main/docs/problems.md. */
        Problem: {
            /** Format: uri-reference */
            type?: string;
            title?: string;
            status?: number;
            detail?: string;
            instance?: string;
            "invalid-params"?: {
                in?: string;
                name?: string;
                reason?: string;
                code?: string;
            }[];
        } & {
            [key: string]: unknown;
        };
        /** @description What the server says of its build, as the `system` Thing's `build`. */
        system_build_value: {
            /** @description The commit, its whole hash; none when the build had no history to ask. */
            commit?: string | null;
            /** @description The commit's date, RFC 3339. */
            committed?: string | null;
            /** @description Where its source is kept. */
            repository?: string | null;
        };
        /** @description Where the camera renders, as `system` reports it. */
        system_compute_value: {
            /** @description `cuda` or `cpu`. */
            backend: string;
            /** @description The GPU's name. */
            device?: string | null;
            /** @description The GPU's memory, bytes. */
            memory?: number | null;
            /** @description Its compute capability, such as `8.6`. */
            compute_capability?: string | null;
            /** @description The newest CUDA its driver runs, such as `13.5`. */
            driver_cuda?: string | null;
            /** @description Why not the GPU, on the CPU. */
            reason?: string | null;
            /** @description The camera's sensor, pixels across and down. */
            sensor: number[];
        };
        system_disks_value: {
            /** @description What Tetera keeps there: `data` or `scratch`. */
            role: string;
            /** @description The folder. */
            path: string;
            /** @description The file system's size, bytes. */
            total: number;
            /** @description Free to Tetera, bytes. */
            free: number;
        }[];
        /** @description The host's memory, bytes. */
        system_memory_value: {
            /** @description In all. */
            total: number;
            /** @description Available to start new work without swapping. */
            available: number;
        };
        /** @description The operating system Tetera runs on. */
        system_platform_value: {
            /** @description The operating system: `linux`, `windows`, … */
            os: string;
            /** @description The kernel's release, such as `6.6.87.2-microsoft-standard-WSL2`. */
            kernel?: string | null;
            /** @description The distribution, such as `Ubuntu 24.04.3 LTS`. */
            distribution?: string | null;
            /** @description Inside WSL, which, and WSL's own version when Windows says: `WSL2 2.6.1.0`. */
            wsl?: string | null;
        };
        system_uptime_value: number;
        system_version_value: string;
        /**
         * @description Represent the input of an action that never takes parameters.
         *
         *     This may be either an empty dictionary or ``None``.
         */
        simulation_clear_input: Record<string, never> | null;
        simulation_clear_output: null;
        simulation_clear_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["simulation_clear_input"];
            output?: components["schemas"]["simulation_clear_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        /** @description The instrument's devices, each by its driver: all virtual unless asked otherwise. */
        simulation_devices_value: {
            /** @description The camera's driver. */
            camera: "virtual" | "fake" | "tucsen";
            /** @description The stage's driver. */
            stage: "virtual";
        };
        simulation_ground_truth_input: {
            /** @description A rectangle on the slide, µm: from `x[0]` to `x[1]` and from `y[0]` to `y[1]`. */
            region: {
                /** @description Its least and greatest x, µm. */
                x: number[];
                /** @description Its least and greatest y, µm. */
                y: number[];
            };
            step: number;
            /** @default true */
            nuclei: boolean;
        };
        /** @description The ground truth over a region of the slide. */
        simulation_ground_truth_output: {
            /** @description The grid's first point, the region's least x and y, µm. */
            origin_um: number[];
            /** @description From one point of the grid to the next, along x and along y, µm. */
            step_um: number;
            /**
             * @description The grid's points along x and along y; each list below holds them row by row, from
             *     the least y, each row from the least x.
             */
            size: number[];
            /** @description At each point, the stage's z at which the section's lower face is in focus, µm. */
            lower_face_z_um: number[];
            /**
             * @description At each point, the stage's z at which the section's middle is in focus, µm: half its
             *     thickness above its lower face, which a fold doubles.
             */
            middle_z_um: number[];
            /**
             * @description At each point, how much of its column is tissue: 0 over glass, 1 over tissue, and
             *     between them at its edge.
             */
            tissue: number[];
            /** @description The nuclei whose centres lie in the region, if asked for. */
            nuclei: {
                /** @description Its centre on the slide, µm. */
                centre_um: number[];
                /** @description The stage's z at which its centre is in focus, µm. */
                z_um: number;
                /** @description Its centre's depth in the section, µm above the section's lower face. */
                depth_um: number;
                /** @description Its semi-axes, µm: along its orientation, across it, and in depth. */
                axes_um: number[];
                /** @description Its orientation, radians counterclockwise from the slide's x axis. */
                angle_rad: number;
            }[];
        };
        simulation_ground_truth_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["simulation_ground_truth_input"];
            output?: components["schemas"]["simulation_ground_truth_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        simulation_inject_input: {
            /** @description An imperfection the simulation shows when asked. */
            imperfection: "stage_stall" | "stage_alarm" | "stage_limit" | "camera_stall";
        };
        simulation_inject_output: null;
        simulation_inject_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["simulation_inject_input"];
            output?: components["schemas"]["simulation_inject_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        simulation_load_input: {
            seed: number;
            /** @default 4 */
            thickness: number;
            /** @default false */
            folds: boolean;
            surface?: {
                /**
                 * @description Its slope in x and in y, µm a mm: within 20 each way.
                 * @default [
                 *       0.3,
                 *       0.2
                 *     ]
                 */
                tilt_um_per_mm: number[];
                /**
                 * @description The bow's height, µm, up if more than 0: within 20.
                 * @default 2
                 */
                bow_um: number;
                /**
                 * @description The bow's width, its Gaussian's σ, mm: 1 to 100.
                 * @default 10
                 */
                bow_width_mm: number;
                /**
                 * @description The bow's centre on the slide, µm.
                 * @default [
                 *       7000,
                 *       6000
                 *     ]
                 */
                bow_centre_um: number[];
            } | null;
            /** @default [] */
            pieces: {
                /** @description Its middle on the slide, µm. */
                centre_um: number[];
                /** @description Its half-widths along x and y, µm: 200 to 50,000. */
                radii_um: number[];
            }[];
        };
        /**
         * @description The sample on the stage: H&E from a seed, a section of a thickness, folded or not, its
         *     surface, its own or the simulator's, and the pieces it is in, if any.
         */
        simulation_load_output: {
            /** @description The seed the sample grows from. */
            seed: number;
            /** @description The section's thickness, µm: 3 to 5. */
            thickness: number;
            /** @description Whether the section lies folded in places. */
            folds: boolean;
            /** @description Its section's surface (P3.05a); the simulator's truths' when not given. */
            surface?: {
                /**
                 * @description Its slope in x and in y, µm a mm: within 20 each way.
                 * @default [
                 *       0.3,
                 *       0.2
                 *     ]
                 */
                tilt_um_per_mm: number[];
                /**
                 * @description The bow's height, µm, up if more than 0: within 20.
                 * @default 2
                 */
                bow_um: number;
                /**
                 * @description The bow's width, its Gaussian's σ, mm: 1 to 100.
                 * @default 10
                 */
                bow_width_mm: number;
                /**
                 * @description The bow's centre on the slide, µm.
                 * @default [
                 *       7000,
                 *       6000
                 *     ]
                 */
                bow_centre_um: number[];
            } | null;
            /**
             * @description The pieces its section is in (P3.09b″), at most 4: none for a section over the whole
             *     slide.
             */
            pieces?: {
                /** @description Its middle on the slide, µm. */
                centre_um: number[];
                /** @description Its half-widths along x and y, µm: 200 to 50,000. */
                radii_um: number[];
            }[];
        };
        simulation_load_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["simulation_load_input"];
            output?: components["schemas"]["simulation_load_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        simulation_load_target_input: {
            /** @description A calibration target the simulator puts on the stage. */
            kind: "micrometer" | "colour_chart" | "checkerboard";
            x?: number | null;
            y?: number | null;
        };
        /** @description The calibration target on the stage. */
        simulation_load_target_output: {
            /** @description Which. */
            kind: "micrometer" | "colour_chart" | "checkerboard";
            /** @description Its centre on the slide, µm. */
            centre: number[];
        };
        simulation_load_target_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["simulation_load_target_input"];
            output?: components["schemas"]["simulation_load_target_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        simulation_sample_value: {
            /** @description The seed the sample grows from. */
            seed: number;
            /** @description The section's thickness, µm: 3 to 5. */
            thickness: number;
            /** @description Whether the section lies folded in places. */
            folds: boolean;
            /** @description Its section's surface (P3.05a); the simulator's truths' when not given. */
            surface?: {
                /**
                 * @description Its slope in x and in y, µm a mm: within 20 each way.
                 * @default [
                 *       0.3,
                 *       0.2
                 *     ]
                 */
                tilt_um_per_mm: number[];
                /**
                 * @description The bow's height, µm, up if more than 0: within 20.
                 * @default 2
                 */
                bow_um: number;
                /**
                 * @description The bow's width, its Gaussian's σ, mm: 1 to 100.
                 * @default 10
                 */
                bow_width_mm: number;
                /**
                 * @description The bow's centre on the slide, µm.
                 * @default [
                 *       7000,
                 *       6000
                 *     ]
                 */
                bow_centre_um: number[];
            } | null;
            /**
             * @description The pieces its section is in (P3.09b″), at most 4: none for a section over the whole
             *     slide.
             */
            pieces?: {
                /** @description Its middle on the slide, µm. */
                centre_um: number[];
                /** @description Its half-widths along x and y, µm: 200 to 50,000. */
                radii_um: number[];
            }[];
        } | null;
        simulation_target_value: {
            /** @description Which. */
            kind: "micrometer" | "colour_chart" | "checkerboard";
            /** @description Its centre on the slide, µm. */
            centre: number[];
        } | null;
        /** @description What the simulator truly does, for calibration to be checked against. */
        simulation_truths_value: {
            /** @description The truths as configured. */
            truths: {
                /**
                 * @description The camera's rotation on its mount, degrees: its rows counterclockwise from the
                 *     stage's x axis.
                 * @default 0.6
                 */
                mounting_angle_deg: number;
                /**
                 * @description Each objective's true magnification over its nominal one, by name; 1 for one not
                 *     named.
                 * @default {
                 *       "10x": 0.988,
                 *       "20x": 1.006,
                 *       "50x": 0.993,
                 *       "5x": 1.008
                 *     }
                 */
                magnification: {
                    [key: string]: number;
                };
                /**
                 * @description Each pixel's offset, a Gaussian's σ, electrons.
                 * @default 3
                 */
                offset_e: number;
                /**
                 * @description Each pixel's response, a Gaussian's σ about 1.
                 * @default 0.01
                 */
                response: number;
                /**
                 * @description The share of pixels that are hot.
                 * @default 0.0002
                 */
                hot_fraction: number;
                /**
                 * @description A hot pixel's dark current, electrons a second, besides the sensor's own.
                 * @default 40000
                 */
                hot_dark_current: number;
                /**
                 * @description The sensor's colour crosstalk: red's, green's and blue's rows, the light's red, green
                 *     and blue each colour of the mosaic sees.
                 * @default [
                 *       [
                 *         0.82,
                 *         0.15,
                 *         0.03
                 *       ],
                 *       [
                 *         0.08,
                 *         0.84,
                 *         0.08
                 *       ],
                 *       [
                 *         0.03,
                 *         0.17,
                 *         0.8
                 *       ]
                 *     ]
                 */
                crosstalk: number[][];
                /**
                 * @description The stage's backlash in x and y, µm (P3.02e): an axis stops half of it short, the way
                 *     it moved.
                 * @default 2
                 */
                stage_backlash_um: number;
                /**
                 * @description Each of the stage's moves' own error in x and y, a Gaussian's σ, µm (P3.02e).
                 * @default 0.2
                 */
                stage_move_um: number;
                /**
                 * @description The section's surface (P3.05a), for a sample that hasn't its own.
                 * @default {
                 *       "tilt_um_per_mm": [
                 *         0.3,
                 *         0.2
                 *       ],
                 *       "bow_um": 2,
                 *       "bow_width_mm": 10,
                 *       "bow_centre_um": [
                 *         7000,
                 *         6000
                 *       ]
                 *     }
                 */
                surface: {
                    /**
                     * @description Its slope in x and in y, µm a mm: within 20 each way.
                     * @default [
                     *       0.3,
                     *       0.2
                     *     ]
                     */
                    tilt_um_per_mm: number[];
                    /**
                     * @description The bow's height, µm, up if more than 0: within 20.
                     * @default 2
                     */
                    bow_um: number;
                    /**
                     * @description The bow's width, its Gaussian's σ, mm: 1 to 100.
                     * @default 10
                     */
                    bow_width_mm: number;
                    /**
                     * @description The bow's centre on the slide, µm.
                     * @default [
                     *       7000,
                     *       6000
                     *     ]
                     */
                    bow_centre_um: number[];
                };
            };
            /** @description Each objective in the catalogue, at its true magnification. */
            objectives: {
                /** @description Its name in the catalogue. */
                name: string;
                /** @description Its nominal magnification. */
                nominal: number;
                /** @description Its true magnification. */
                magnification: number;
                /** @description A sensor pixel at the sample through it, µm, unbinned. */
                pixel_um: number;
            }[];
            /** @description The stage micrometer. */
            micrometer: {
                /** @description Its lines, µm apart, along x and along y. */
                pitch_um: number;
                /** @description A line's width, µm. */
                line_um: number;
                /** @description A line's transmittance. */
                line_transmittance: number;
                /** @description The side of the square its grid covers, µm. */
                side_um: number;
            };
            /** @description The colour chart. */
            chart: {
                /** @description Its patches across and down. */
                columns: number;
                /** @description Its rows. */
                rows: number;
                /** @description A patch's side, µm. */
                patch_um: number;
                /** @description From one patch's centre to the next's, µm. */
                pitch_um: number;
                /**
                 * @description Each patch's transmittance in red, green and blue, linear, row by row from the least
                 *     y, each from the least x: its reference values, as linear sRGB.
                 */
                patches: number[][];
            };
            /** @description The checkerboard (P5.04b). */
            checkerboard: {
                /** @description A square's side, µm. */
                side_um: number;
                /** @description Its dark squares' transmittance. */
                dark_transmittance: number;
                /** @description The side of the square it covers, µm. */
                extent_um: number;
            };
            /**
             * @description The point the section's surface tilts about, µm, where its lower face is in focus at
             *     `section_z`: the simulator's start (P3.05a).
             */
            pivot_um: number[];
        };
        /**
         * @description Represent the input of an action that never takes parameters.
         *
         *     This may be either an empty dictionary or ``None``.
         */
        simulation_unload_input: Record<string, never> | null;
        simulation_unload_output: null;
        simulation_unload_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["simulation_unload_input"];
            output?: components["schemas"]["simulation_unload_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        /**
         * @description Represent the input of an action that never takes parameters.
         *
         *     This may be either an empty dictionary or ``None``.
         */
        camera_balance_for_light_input: Record<string, never> | null;
        /**
         * @description Red's, green's and blue's gains, as the preview balances a raw frame (P1.14a). Each is above
         *     zero, as the preview takes them: a write of one that isn't is refused (P4.11a′).
         */
        camera_balance_for_light_output: {
            /** @description Red's gain. */
            red: number;
            /** @description Green's gain. */
            green: number;
            /** @description Blue's gain. */
            blue: number;
        };
        camera_balance_for_light_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["camera_balance_for_light_input"];
            output?: components["schemas"]["camera_balance_for_light_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        /** @description Binning: how many sensor pixels across and down make one, 1 to 4 each way. */
        camera_binning_value: {
            /** @description Across. */
            x: number;
            /** @description Down. */
            y: number;
        };
        camera_bit_depth_value: number;
        /** @description What a camera can do. */
        camera_capabilities_value: {
            /** @description Its maker and model. */
            model: string;
            /** @description Its sensor's Bayer pattern. */
            pattern: "RGGB" | "GRBG" | "GBRG" | "BGGR";
            /** @description Its modes; the first is the default. */
            modes: {
                /** @description Its number, as the driver knows it. */
                id: number;
                /** @description Its name, for people. */
                name: string;
                /** @description The sensor's width read out, in pixels. */
                width: number;
                /** @description Its height. */
                height: number;
                /** @description The bit depths it reads out at. */
                bit_depths: number[];
                /** @description Its fastest frame rate, whole frame and shortest exposure, in 8 bits. */
                max_fps: number;
                /**
                 * @description The same in 16-bit words, 12 or 16 bits a sample: as fast, or slower where the link
                 *     carries twice the bytes.
                 */
                max_fps_16: number;
                /**
                 * @description A pixel's size on the sensor in this mode, µm, a binned mode's pixel being its sites
                 *     together; unknown when `None` (P4.06a′). With the objective's magnification it gives a
                 *     pixel's size on the slide before any calibration (Q86).
                 */
                pixel_um?: number | null;
            }[];
            /** @description The binnings it offers; no binning is always one. */
            binnings: {
                /** @description Across. */
                x: number;
                /** @description Down. */
                y: number;
            }[];
            /** @description The steps an ROI's corner and size come in, across and down, if it takes ROIs. */
            roi_step?: [
                number,
                number
            ] | null;
            /** @description The exposures it takes, in ms. */
            exposure_ms: {
                /** @description The least. */
                min: number;
                /** @description The most. */
                max: number;
            };
            /** @description The gains it takes. */
            gain: {
                /** @description The least. */
                min: number;
                /** @description The most. */
                max: number;
            };
            /** @description The triggers it takes; free-running is always one. */
            triggers: ("free_run" | "software" | "external")[];
        };
        /** @description How a camera is set. */
        camera_config_value: {
            /** @description The mode, by its number. */
            mode: number;
            /** @description The bit depth, one the mode offers. */
            bit_depth: number;
            /** @description The binning. */
            binning: {
                /** @description Across. */
                x: number;
                /** @description Down. */
                y: number;
            };
            /** @description The region of the sensor read out, before binning; the whole sensor when `None`. */
            roi?: {
                /** @description Its first column. */
                x: number;
                /** @description Its first row. */
                y: number;
                /** @description Its width in pixels. */
                width: number;
                /** @description Its height in pixels. */
                height: number;
            } | null;
            /** @description The exposure, in ms. */
            exposure: number;
            /** @description The gain. */
            gain: number;
            /** @description What starts each frame. */
            trigger: "free_run" | "software" | "external";
        };
        camera_configured_value: {
            /** @description The mode, by its number. */
            mode: number;
            /** @description The bit depth, one the mode offers. */
            bit_depth: number;
            /** @description The binning. */
            binning: {
                /** @description Across. */
                x: number;
                /** @description Down. */
                y: number;
            };
            /** @description The region of the sensor read out, before binning; the whole sensor when `None`. */
            roi?: {
                /** @description Its first column. */
                x: number;
                /** @description Its first row. */
                y: number;
                /** @description Its width in pixels. */
                width: number;
                /** @description Its height in pixels. */
                height: number;
            } | null;
            /** @description The exposure, in ms. */
            exposure: number;
            /** @description The gain. */
            gain: number;
            /** @description What starts each frame. */
            trigger: "free_run" | "software" | "external";
        } | null;
        camera_disconnected_value: {
            /**
             * Format: date-time
             * @description When its driver said it gone, by the server's clock.
             */
            since: string;
            /** @description Why, in the driver's words. */
            why: string;
        } | null;
        camera_exposure_value: number;
        /** @description What a stream has done since it started. */
        camera_frames_value: {
            /** @description Frames delivered. */
            delivered: number;
            /** @description Frames dropped before them. */
            dropped: number;
        };
        camera_gain_value: number;
        camera_last_frame_value: {
            /** @description The frame's place in the camera's stream, from 0. */
            seq: number;
            /** @description When the first row's exposure started. */
            exposure_start: number;
            /** @description When the first row's exposure ended. */
            exposure_end: number;
            /**
             * @description Whether the exposure's start and end were estimated, not stamped: a camera that times
             *     no frame of its own has them from its arrival, less the readout, and less the exposure
             *     (P5.03b, Q99). Absent in frames kept before, which read as stamped.
             * @default false
             */
            times_estimated: boolean;
            /**
             * @description With a rolling shutter, the time from one row's start to the next's, in ms;
             *     `null` for a global shutter.
             */
            line_time?: number | null;
            /** @description The exposure the camera was set to, in ms. */
            exposure: number;
            /** @description The camera's gain. */
            gain: number;
            /** @description The camera's mode, as its driver numbers them. */
            mode: number;
            /** @description The binning. */
            binning: {
                /** @description Across. */
                x: number;
                /** @description Down. */
                y: number;
            };
            /** @description The region of the sensor read out. */
            roi: {
                /** @description Its first column. */
                x: number;
                /** @description Its first row. */
                y: number;
                /** @description Its width in pixels. */
                width: number;
                /** @description Its height in pixels. */
                height: number;
            };
            /** @description The black level, in the frame's sample units. */
            black_level: number;
            /** @description The objective fitted, by name. */
            objective?: string | null;
            /** @description The light's state. */
            light?: {
                /** @description Whether it was on. */
                on: boolean;
                /** @description Its intensity, from 0 to 1. */
                intensity: number;
                /** @description Its colour temperature in kelvin, where the light reports one. */
                colour_temperature_k?: number | null;
            } | null;
            /** @description The stage's position at the exposure's midpoint, where it is known. */
            position?: {
                /** @description Along x. */
                x: number;
                /** @description Along y. */
                y: number;
                /** @description Along z, the focus axis. */
                z: number;
            } | null;
            /**
             * @description Where the stage truly was at the exposure's midpoint: the simulator's truth (P3.02e),
             *     which no real camera knows. Its stage reports where it was sent.
             */
            truth?: {
                /** @description Along x. */
                x: number;
                /** @description Along y. */
                y: number;
                /** @description Along z, the focus axis. */
                z: number;
            } | null;
            /** @description Frames the camera dropped just before this one. */
            dropped_before: number;
            /** @description What was done with its rows, in a dataset straightened (P5.06d): absent in any other. */
            straightened?: ({
                /** @constant */
                rows: "moved";
            } | {
                /** @constant */
                rows: "left";
                /** @description Why. */
                why: "small" | "blank" | "still" | "unlike" | "in_step" | "short";
            }) | null;
        } | null;
        camera_mode_value: number;
        /** @description How a frame's pixels are stored. */
        camera_pixel_format_value: {
            /** @constant */
            kind: "bayer8";
            /** @description The mosaic's tile. */
            pattern: "RGGB" | "GRBG" | "GBRG" | "BGGR";
        } | {
            /** @constant */
            kind: "bayer16";
            /** @description The mosaic's tile. */
            pattern: "RGGB" | "GRBG" | "GBRG" | "BGGR";
            /** @description How many bits the sensor gives, 1 to 16. */
            significant_bits: number;
        } | {
            /** @constant */
            kind: "mono8";
        } | {
            /** @constant */
            kind: "mono16";
        } | {
            /** @constant */
            kind: "rgb8";
        } | {
            /** @constant */
            kind: "rgb16";
        } | {
            /** @constant */
            kind: "rgba8";
        } | {
            /** @constant */
            kind: "planar_f32";
            /** @description How many planes, 1 or more. */
            planes: number;
        };
        camera_roi_value: {
            /** @description Its first column. */
            x: number;
            /** @description Its first row. */
            y: number;
            /** @description Its width in pixels. */
            width: number;
            /** @description Its height in pixels. */
            height: number;
        } | null;
        /**
         * @description Represent the input of an action that never takes parameters.
         *
         *     This may be either an empty dictionary or ``None``.
         */
        camera_start_streaming_input: Record<string, never> | null;
        camera_start_streaming_output: null;
        camera_start_streaming_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["camera_start_streaming_input"];
            output?: components["schemas"]["camera_start_streaming_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        /**
         * @description Represent the input of an action that never takes parameters.
         *
         *     This may be either an empty dictionary or ``None``.
         */
        camera_stop_streaming_input: Record<string, never> | null;
        camera_stop_streaming_output: null;
        camera_stop_streaming_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["camera_stop_streaming_input"];
            output?: components["schemas"]["camera_stop_streaming_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        camera_streaming_value: boolean;
        /**
         * @description Red's, green's and blue's gains, as the preview balances a raw frame (P1.14a). Each is above
         *     zero, as the preview takes them: a write of one that isn't is refused (P4.11a′).
         */
        camera_white_balance_value: {
            /** @description Red's gain. */
            red: number;
            /** @description Green's gain. */
            green: number;
            /** @description Blue's gain. */
            blue: number;
        };
        stage_alarm_value: string | null;
        /** @description What a stage can do. */
        stage_capabilities_value: {
            /** @description Its maker and model. */
            model: string;
            /** @description Its axes. */
            axes: {
                /** @description Which axis. */
                axis: "x" | "y" | "z";
                /** @description Its travel, in µm. */
                travel: {
                    /** @description The least. */
                    min: number;
                    /** @description The most. */
                    max: number;
                };
                /** @description Its fastest speed, in µm/s. */
                max_speed: number;
                /**
                 * @description How fast it speeds up and slows down, in µm/s²: with the speed, the time a move takes
                 *     (ADR-0022).
                 */
                acceleration: number;
            }[];
            /** @description Its smallest step, in µm: a move ends within this of its target. */
            resolution: number;
            /** @description Where homing takes it, if it homes. */
            home?: {
                /** @description Along x. */
                x: number;
                /** @description Along y. */
                y: number;
                /** @description Along z, the focus axis. */
                z: number;
            } | null;
        };
        /**
         * @description Represent the input of an action that never takes parameters.
         *
         *     This may be either an empty dictionary or ``None``.
         */
        stage_halt_input: Record<string, never> | null;
        /** @description Where a stage is, what it is doing, and when it was read. */
        stage_halt_output: {
            /** @description Its position. */
            position: {
                /** @description Along x. */
                x: number;
                /** @description Along y. */
                y: number;
                /** @description Along z, the focus axis. */
                z: number;
            };
            /** @description Its state. */
            state: "idle" | "moving" | "jogging" | "homing" | "alarm";
            /** @description When it was read, by the stage's clock. */
            at: number;
        };
        stage_halt_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["stage_halt_input"];
            output?: components["schemas"]["stage_halt_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        /**
         * @description Represent the input of an action that never takes parameters.
         *
         *     This may be either an empty dictionary or ``None``.
         */
        stage_home_input: Record<string, never> | null;
        /** @description Where a stage is, what it is doing, and when it was read. */
        stage_home_output: {
            /** @description Its position. */
            position: {
                /** @description Along x. */
                x: number;
                /** @description Along y. */
                y: number;
                /** @description Along z, the focus axis. */
                z: number;
            };
            /** @description Its state. */
            state: "idle" | "moving" | "jogging" | "homing" | "alarm";
            /** @description When it was read, by the stage's clock. */
            at: number;
        };
        stage_home_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["stage_home_input"];
            output?: components["schemas"]["stage_home_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        stage_jog_input: {
            /** @description One of the stage's axes. */
            axis: "x" | "y" | "z";
            speed: number;
            /** @default 500 */
            hold_ms: number;
        };
        stage_jog_output: null;
        stage_jog_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["stage_jog_input"];
            output?: components["schemas"]["stage_jog_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        stage_move_by_input: {
            /** @default 0 */
            dx: number;
            /** @default 0 */
            dy: number;
            /** @default 0 */
            dz: number;
            speed?: number | null;
        };
        /** @description Where a stage is, what it is doing, and when it was read. */
        stage_move_by_output: {
            /** @description Its position. */
            position: {
                /** @description Along x. */
                x: number;
                /** @description Along y. */
                y: number;
                /** @description Along z, the focus axis. */
                z: number;
            };
            /** @description Its state. */
            state: "idle" | "moving" | "jogging" | "homing" | "alarm";
            /** @description When it was read, by the stage's clock. */
            at: number;
        };
        stage_move_by_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["stage_move_by_input"];
            output?: components["schemas"]["stage_move_by_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        stage_move_to_input: {
            x: number;
            y: number;
            z: number;
            speed?: number | null;
        };
        /** @description Where a stage is, what it is doing, and when it was read. */
        stage_move_to_output: {
            /** @description Its position. */
            position: {
                /** @description Along x. */
                x: number;
                /** @description Along y. */
                y: number;
                /** @description Along z, the focus axis. */
                z: number;
            };
            /** @description Its state. */
            state: "idle" | "moving" | "jogging" | "homing" | "alarm";
            /** @description When it was read, by the stage's clock. */
            at: number;
        };
        stage_move_to_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["stage_move_to_input"];
            output?: components["schemas"]["stage_move_to_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        stage_moving_value: boolean;
        /** @description A position of the stage, in micrometres. */
        stage_position_value: {
            /** @description Along x. */
            x: number;
            /** @description Along y. */
            y: number;
            /** @description Along z, the focus axis. */
            z: number;
        };
        stage_speed_value: number;
        /** @description What a stage is doing. */
        stage_state_value: "idle" | "moving" | "jogging" | "homing" | "alarm";
        /**
         * @description Represent the input of an action that never takes parameters.
         *
         *     This may be either an empty dictionary or ``None``.
         */
        stage_stop_jog_input: Record<string, never> | null;
        /** @description Where a stage is, what it is doing, and when it was read. */
        stage_stop_jog_output: {
            /** @description Its position. */
            position: {
                /** @description Along x. */
                x: number;
                /** @description Along y. */
                y: number;
                /** @description Along z, the focus axis. */
                z: number;
            };
            /** @description Its state. */
            state: "idle" | "moving" | "jogging" | "homing" | "alarm";
            /** @description When it was read, by the stage's clock. */
            at: number;
        };
        stage_stop_jog_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["stage_stop_jog_input"];
            output?: components["schemas"]["stage_stop_jog_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        objective_catalogue_value: {
            /** @description The name the user knows it by, such as `10x`. */
            name: string;
            /** @description Its maker and model. */
            model: string;
            /** @description Its magnification, with the tube lens it was made for. */
            magnification: number;
            /** @description Its numerical aperture. */
            numerical_aperture: number;
            /** @description From its front to the sample in focus, in mm. */
            working_distance_mm: number;
        }[];
        objective_current_value: {
            /** @description The name the user knows it by, such as `10x`. */
            name: string;
            /** @description Its maker and model. */
            model: string;
            /** @description Its magnification, with the tube lens it was made for. */
            magnification: number;
            /** @description Its numerical aperture. */
            numerical_aperture: number;
            /** @description From its front to the sample in focus, in mm. */
            working_distance_mm: number;
        } | null;
        objective_fitted_value: string | null;
        objective_objective_value: {
            /** @description The name the user knows it by, such as `10x`. */
            name: string;
            /** @description Its maker and model. */
            model: string;
            /** @description Its magnification, with the tube lens it was made for. */
            magnification: number;
            /** @description Its numerical aperture. */
            numerical_aperture: number;
            /** @description From its front to the sample in focus, in mm. */
            working_distance_mm: number;
        } | null;
        /**
         * @description Represent the input of an action that never takes parameters.
         *
         *     This may be either an empty dictionary or ``None``.
         */
        objective_remove_input: Record<string, never> | null;
        objective_remove_output: null;
        objective_remove_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["objective_remove_input"];
            output?: components["schemas"]["objective_remove_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        /** @description What a light can do. */
        illumination_capabilities_value: {
            /** @description Its maker and model. */
            model: string;
            /** @description Its channels. */
            channels: {
                /** @description Its name, such as `transmitted`. */
                name: string;
                /** @description Whether its intensity is set between 0 and 1; if not, it is 0 or 1. */
                dimmable: boolean;
                /** @description The colour temperatures it gives, in kelvin, if they can be set. */
                colour_temperature_k?: {
                    /** @description The least. */
                    min: number;
                    /** @description The most. */
                    max: number;
                } | null;
            }[];
        };
        illumination_colour_temperature_value: number | null;
        illumination_intensity_value: number;
        illumination_on_value: boolean;
        illumination_state_value: {
            /** @description Whether it was on. */
            on: boolean;
            /** @description Its intensity, from 0 to 1. */
            intensity: number;
            /** @description Its colour temperature in kelvin, where the light reports one. */
            colour_temperature_k?: number | null;
        } | null;
        /**
         * @description What a preview session makes. Its schema holds the viewport, the quality and the rate to what
         *     [`check`](Self::check) takes, so the preview's defaults refuse what a session can't make
         *     (P4.11a′).
         */
        preview_defaults_value: {
            /**
             * @description The viewport's width: the widest preview, pixels. The preview keeps the frame's shape
             *     within the viewport.
             * @default 1920
             */
            width: number;
            /**
             * @description The viewport's height.
             * @default 1280
             */
            height: number;
            /** @description The region of the frame shown, in its pixels; the whole frame when `None`. */
            roi?: {
                /** @description Its first column. */
                x: number;
                /** @description Its first row. */
                y: number;
                /** @description Its width in pixels. */
                width: number;
                /** @description Its height in pixels. */
                height: number;
            } | null;
            /**
             * @description The JPEG's quality, 1 to 100.
             * @default 80
             */
            quality: number;
            /**
             * @description The most previews a second; the camera's own rate when it is slower.
             * @default 60
             */
            max_rate: number;
            /**
             * @description Red's, green's and blue's gains.
             * @default [
             *       1,
             *       1,
             *       1
             *     ]
             */
            white_balance: number[];
            /**
             * @description A recipe, by its name, run on each preview's image before it is encoded: its one input
             *     the 8-bit image, its one output the 8-bit image shown (P2.03a). The session's recipe
             *     source finds it; with none, a preview with a recipe fails.
             */
            recipe?: string | null;
            /**
             * @description Each preview's image steadied against the microscope's vibration, and straightened,
             *     after the recipe and before it is encoded (P5.06c).
             * @default true
             */
            steady: boolean;
        };
        preview_sessions_value: {
            /** @description Its number, from 1 since the server started. */
            id: number;
            /** @description What it makes. */
            params: {
                /**
                 * @description The viewport's width: the widest preview, pixels. The preview keeps the frame's shape
                 *     within the viewport.
                 * @default 1920
                 */
                width: number;
                /**
                 * @description The viewport's height.
                 * @default 1280
                 */
                height: number;
                /** @description The region of the frame shown, in its pixels; the whole frame when `None`. */
                roi?: {
                    /** @description Its first column. */
                    x: number;
                    /** @description Its first row. */
                    y: number;
                    /** @description Its width in pixels. */
                    width: number;
                    /** @description Its height in pixels. */
                    height: number;
                } | null;
                /**
                 * @description The JPEG's quality, 1 to 100.
                 * @default 80
                 */
                quality: number;
                /**
                 * @description The most previews a second; the camera's own rate when it is slower.
                 * @default 60
                 */
                max_rate: number;
                /**
                 * @description Red's, green's and blue's gains.
                 * @default [
                 *       1,
                 *       1,
                 *       1
                 *     ]
                 */
                white_balance: number[];
                /**
                 * @description A recipe, by its name, run on each preview's image before it is encoded: its one input
                 *     the 8-bit image, its one output the 8-bit image shown (P2.03a). The session's recipe
                 *     source finds it; with none, a preview with a recipe fails.
                 */
                recipe?: string | null;
                /**
                 * @description Each preview's image steadied against the microscope's vibration, and straightened,
                 *     after the recipe and before it is encoded (P5.06c).
                 * @default true
                 */
                steady: boolean;
            };
            /** @description The slow link's step: 0 at its best, up to 4 (ADR-0019). */
            link_step: number;
            /** @description What its session has done. */
            stats: {
                /** @description Previews made. */
                previews: number;
                /**
                 * @description Frames replaced by newer ones before the session took them: while it worked, or
                 *     waited to keep to its maximum rate.
                 */
                replaced: number;
                /** @description Frames that failed, and why the last did. */
                failed: number;
                /** @description Previews a second over the last second. */
                rate: number;
                /** @description Each stage's mean time over the last second. */
                mean: {
                    /**
                     * @description The frame to a mosaic, cropped: ms. On the GPU, the whole frame's copy there, once a
                     *     frame for every session that shares its uploads (P5.06b).
                     */
                    convert: number;
                    /** @description The live recipe: binned, demosaicked, resized and coloured, with its copies: ms. */
                    isp: number;
                    /**
                     * @description The image steadied, or 0 when it isn't asked for: ms (P5.06c).
                     * @default 0
                     */
                    steady: number;
                    /** @description The JPEG: ms. */
                    jpeg: number;
                    /** @description All of it, the frame taken to the JPEG made: ms. */
                    total: number;
                };
            };
            /** @description Frames sent. */
            sent: number;
            /** @description Frames the socket hadn't taken yet, replaced by newer ones. */
            dropped: number;
            /** @description Frames sent and not yet acknowledged. */
            in_flight: number;
            /**
             * @description From the last acknowledged frame's exposure's end to its acknowledgement, ms: an
             *     upper bound on the time to the client's paint.
             */
            latency?: number | null;
        }[];
        preview_statistics_value: {
            /** @description The frame's number. */
            seq: number;
            /** @description When its exposure started. */
            exposure_start: number;
            /** @description The full scale: the greatest count its bits hold. */
            full_scale: number;
            /** @description Each colour's histogram, its bins evenly from 0 to the full scale. */
            histogram: number[][];
            /** @description The saturation mask's size, cells across and down. */
            mask: number[];
            /** @description The mask, row by row: a cell is saturated when a site in it is at the full scale. */
            saturated: boolean[];
            /** @description The share of sites at the full scale. */
            saturated_fraction: number;
            /** @description Each colour along the profile's row, a value for each 2 × 2 cell. */
            row_profile: number[][];
            /** @description Each colour down the profile's column. */
            column_profile: number[][];
            /** @description The row the row profile runs along, in the frame's pixels. */
            row: number;
            /** @description The column the column profile runs down. */
            column: number;
            /**
             * @description The region `roi` is of, in the frame's pixels: the one asked for, clipped to the frame,
             *     or the whole frame. A client tells by it which region the statistics are of.
             */
            region: {
                /** @description Its first column. */
                x: number;
                /** @description Its first row. */
                y: number;
                /** @description Its width in pixels. */
                width: number;
                /** @description Its height in pixels. */
                height: number;
            };
            /** @description Each colour's statistics in the region. */
            roi: {
                /** @description The mean count. */
                mean: number;
                /** @description The standard deviation. */
                std: number;
                /** @description The least count. */
                min: number;
                /** @description The greatest. */
                max: number;
                /** @description The sites counted. */
                count: number;
            }[];
            /**
             * @description Green's mean squared difference between sites two apart along a row (Brenner's
             *     measure), over the full scale squared: larger when sharper.
             */
            focus: number;
        } | null;
        /**
         * @description What the live statistics are worked out over, in the frame's pixels: each `null` for the
         *     server's own. Written whole: what it leaves out is `null`.
         */
        preview_statistics_region_value: {
            /** @description The region whose statistics are worked out; the whole frame when `null`. */
            roi?: {
                /** @description Its first column. */
                x: number;
                /** @description Its first row. */
                y: number;
                /** @description Its width in pixels. */
                width: number;
                /** @description Its height in pixels. */
                height: number;
            } | null;
            /** @description The row the row profile runs along; the middle when `null`. */
            row?: number | null;
            /** @description The column the column profile runs down; the middle when `null`. */
            column?: number | null;
        };
        jobs_active_value: {
            /** @description Its id: a UUID v7, so ids sort by when their jobs were made. */
            id: string;
            /** @description Which runs it. */
            kind: "hardware" | "compute";
            /** @description What it does, such as `capture` or `autofocus`. */
            name: string;
            /** @description Where it stands. */
            state: "queued" | "running" | "succeeded" | "failed" | "cancelled";
            /** @description How far it has got, 0 to 1. */
            progress: number;
            /** @description What it is doing, or did last. */
            message: string;
            /** @description Its log, the latest lines. */
            log: {
                /**
                 * Format: date-time
                 * @description When it was written.
                 */
                time: string;
                /** @description What it says. */
                text: string;
            }[];
            /** @description Its result, once it has succeeded. */
            result?: unknown;
            /** @description Why it failed. */
            error?: string | null;
            /** @description Whether it has been asked to stop. */
            cancel_requested: boolean;
            /** @description The VRAM it asked for, bytes: compute jobs only. */
            vram: number;
            /**
             * Format: date-time
             * @description When it was submitted.
             */
            created: string;
            /** @description When it started. */
            started?: string | null;
            /** @description When it ended. */
            finished?: string | null;
        }[];
        jobs_cancel_input: {
            id: string;
        };
        /** @description A job. */
        jobs_cancel_output: {
            /** @description Its id: a UUID v7, so ids sort by when their jobs were made. */
            id: string;
            /** @description Which runs it. */
            kind: "hardware" | "compute";
            /** @description What it does, such as `capture` or `autofocus`. */
            name: string;
            /** @description Where it stands. */
            state: "queued" | "running" | "succeeded" | "failed" | "cancelled";
            /** @description How far it has got, 0 to 1. */
            progress: number;
            /** @description What it is doing, or did last. */
            message: string;
            /** @description Its log, the latest lines. */
            log: {
                /**
                 * Format: date-time
                 * @description When it was written.
                 */
                time: string;
                /** @description What it says. */
                text: string;
            }[];
            /** @description Its result, once it has succeeded. */
            result?: unknown;
            /** @description Why it failed. */
            error?: string | null;
            /** @description Whether it has been asked to stop. */
            cancel_requested: boolean;
            /** @description The VRAM it asked for, bytes: compute jobs only. */
            vram: number;
            /**
             * Format: date-time
             * @description When it was submitted.
             */
            created: string;
            /** @description When it started. */
            started?: string | null;
            /** @description When it ended. */
            finished?: string | null;
        };
        jobs_cancel_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["jobs_cancel_input"];
            output?: components["schemas"]["jobs_cancel_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        /** @description A job. */
        jobs_changed_data: {
            /** @description Its id: a UUID v7, so ids sort by when their jobs were made. */
            id: string;
            /** @description Which runs it. */
            kind: "hardware" | "compute";
            /** @description What it does, such as `capture` or `autofocus`. */
            name: string;
            /** @description Where it stands. */
            state: "queued" | "running" | "succeeded" | "failed" | "cancelled";
            /** @description How far it has got, 0 to 1. */
            progress: number;
            /** @description What it is doing, or did last. */
            message: string;
            /** @description Its log, the latest lines. */
            log: {
                /**
                 * Format: date-time
                 * @description When it was written.
                 */
                time: string;
                /** @description What it says. */
                text: string;
            }[];
            /** @description Its result, once it has succeeded. */
            result?: unknown;
            /** @description Why it failed. */
            error?: string | null;
            /** @description Whether it has been asked to stop. */
            cancel_requested: boolean;
            /** @description The VRAM it asked for, bytes: compute jobs only. */
            vram: number;
            /**
             * Format: date-time
             * @description When it was submitted.
             */
            created: string;
            /** @description When it started. */
            started?: string | null;
            /** @description When it ended. */
            finished?: string | null;
        };
        jobs_get_input: {
            id: string;
        };
        /** @description A job. */
        jobs_get_output: {
            /** @description Its id: a UUID v7, so ids sort by when their jobs were made. */
            id: string;
            /** @description Which runs it. */
            kind: "hardware" | "compute";
            /** @description What it does, such as `capture` or `autofocus`. */
            name: string;
            /** @description Where it stands. */
            state: "queued" | "running" | "succeeded" | "failed" | "cancelled";
            /** @description How far it has got, 0 to 1. */
            progress: number;
            /** @description What it is doing, or did last. */
            message: string;
            /** @description Its log, the latest lines. */
            log: {
                /**
                 * Format: date-time
                 * @description When it was written.
                 */
                time: string;
                /** @description What it says. */
                text: string;
            }[];
            /** @description Its result, once it has succeeded. */
            result?: unknown;
            /** @description Why it failed. */
            error?: string | null;
            /** @description Whether it has been asked to stop. */
            cancel_requested: boolean;
            /** @description The VRAM it asked for, bytes: compute jobs only. */
            vram: number;
            /**
             * Format: date-time
             * @description When it was submitted.
             */
            created: string;
            /** @description When it started. */
            started?: string | null;
            /** @description When it ended. */
            finished?: string | null;
        };
        jobs_get_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["jobs_get_input"];
            output?: components["schemas"]["jobs_get_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        jobs_list_input: {
            limit?: number | null;
        };
        jobs_list_output: {
            /** @description Its id: a UUID v7, so ids sort by when their jobs were made. */
            id: string;
            /** @description Which runs it. */
            kind: "hardware" | "compute";
            /** @description What it does, such as `capture` or `autofocus`. */
            name: string;
            /** @description Where it stands. */
            state: "queued" | "running" | "succeeded" | "failed" | "cancelled";
            /** @description How far it has got, 0 to 1. */
            progress: number;
            /** @description What it is doing, or did last. */
            message: string;
            /** @description Its log, the latest lines. */
            log: {
                /**
                 * Format: date-time
                 * @description When it was written.
                 */
                time: string;
                /** @description What it says. */
                text: string;
            }[];
            /** @description Its result, once it has succeeded. */
            result?: unknown;
            /** @description Why it failed. */
            error?: string | null;
            /** @description Whether it has been asked to stop. */
            cancel_requested: boolean;
            /** @description The VRAM it asked for, bytes: compute jobs only. */
            vram: number;
            /**
             * Format: date-time
             * @description When it was submitted.
             */
            created: string;
            /** @description When it started. */
            started?: string | null;
            /** @description When it ended. */
            finished?: string | null;
        }[];
        jobs_list_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["jobs_list_input"];
            output?: components["schemas"]["jobs_list_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        capture_capture_input: {
            project: string;
            name: string;
            /** @description What a capture takes. */
            kind: {
                /** @constant */
                kind: "single";
            } | {
                /** @constant */
                kind: "series";
                /** @description How many. */
                count: number;
                /** @description From one frame's start to the next's, ms. */
                interval_ms: number;
            } | {
                /** @constant */
                kind: "burst";
                /** @description How many. */
                count: number;
            };
            mode?: number | null;
            bit_depth?: number | null;
            exposure_ms?: number | null;
            straighten?: boolean | null;
        };
        /** @description A job. */
        capture_capture_output: {
            /** @description Its id: a UUID v7, so ids sort by when their jobs were made. */
            id: string;
            /** @description Which runs it. */
            kind: "hardware" | "compute";
            /** @description What it does, such as `capture` or `autofocus`. */
            name: string;
            /** @description Where it stands. */
            state: "queued" | "running" | "succeeded" | "failed" | "cancelled";
            /** @description How far it has got, 0 to 1. */
            progress: number;
            /** @description What it is doing, or did last. */
            message: string;
            /** @description Its log, the latest lines. */
            log: {
                /**
                 * Format: date-time
                 * @description When it was written.
                 */
                time: string;
                /** @description What it says. */
                text: string;
            }[];
            /** @description Its result, once it has succeeded. */
            result?: unknown;
            /** @description Why it failed. */
            error?: string | null;
            /** @description Whether it has been asked to stop. */
            cancel_requested: boolean;
            /** @description The VRAM it asked for, bytes: compute jobs only. */
            vram: number;
            /**
             * Format: date-time
             * @description When it was submitted.
             */
            created: string;
            /** @description When it started. */
            started?: string | null;
            /** @description When it ended. */
            finished?: string | null;
        };
        capture_capture_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["capture_capture_input"];
            output?: components["schemas"]["capture_capture_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        capture_last_value: {
            /** @description The dataset it made: straightened, if that was asked. */
            dataset: {
                /** @description Its id. */
                id: string;
                /** @description Its project's name. */
                project: string;
                /** @description Its name. */
                name: string;
                /** @description What made it. */
                kind: string;
                /**
                 * Format: date-time
                 * @description When it was made.
                 */
                created: string;
                /** @description Its frames. */
                frames: number;
                /** @description The bytes its files take. */
                bytes: number;
                /** @description Its folder, in the data root. */
                path: string;
                /** @description Whether it is complete: else it is being written. */
                complete: boolean;
                /** @description For a result, the dataset it was derived from. */
                source?: string | null;
            };
            /** @description What straightening did, and the raw's dataset, if it was asked. */
            straightened?: {
                /** @description The dataset of the frames as the camera gave them. */
                raw: {
                    /** @description Its id. */
                    id: string;
                    /** @description Its project's name. */
                    project: string;
                    /** @description Its name. */
                    name: string;
                    /** @description What made it. */
                    kind: string;
                    /**
                     * Format: date-time
                     * @description When it was made.
                     */
                    created: string;
                    /** @description Its frames. */
                    frames: number;
                    /** @description The bytes its files take. */
                    bytes: number;
                    /** @description Its folder, in the data root. */
                    path: string;
                    /** @description Whether it is complete: else it is being written. */
                    complete: boolean;
                    /** @description For a result, the dataset it was derived from. */
                    source?: string | null;
                };
                /** @description The frames whose rows were moved back. */
                moved: number;
                /** @description The frames left as they came, their metadata saying why. */
                left: number;
            } | null;
            /** @description The switch to the capture's mode, its first frame made, ms. */
            switch_ms: number;
            /** @description The switch back, the live view restarted if it ran, ms. */
            back_ms: number;
            /** @description Frames the camera dropped during a burst: 0 when none was lost. */
            missing: number;
        } | null;
        datasets_artifacts_input: {
            id: string;
        };
        datasets_artifacts_output: {
            /** @description It, as the index has it. */
            info: {
                /** @description Its id. */
                id: string;
                /** @description The dataset it is kept with. */
                dataset: string;
                /** @description Its kind. */
                kind: "image" | "pyramid" | "volume" | "table" | "annotations" | "report";
                /** @description Its name. */
                name: string;
                /**
                 * @description What it is, in a sentence.
                 * @default
                 */
                summary: string;
                /** @description The dataset's frame that it is about, if it is about one. */
                frame?: number | null;
                /**
                 * Format: date-time
                 * @description When it was made.
                 */
                created: string;
                /** @description What made it. */
                maker: {
                    /** @description The extension's id: none if Tetera made it. */
                    extension?: string | null;
                    /** @description The extension's version, or Tetera's. */
                    version: string;
                    /** @description The node's id, or the workflow's. */
                    id: string;
                    /** @description Its parameters. */
                    parameters?: unknown;
                };
                /** @description Its provenance's key, if it was made by a run of a recipe. */
                key?: string | null;
                /** @description What it holds: a table's columns, an image's size, and so on. */
                about: unknown;
                /**
                 * @description Its files, by their paths in the dataset's folder.
                 * @default []
                 */
                files: {
                    /** @description Its path, in the dataset's folder. */
                    path: string;
                    /**
                     * @description What it is: `ome-zarr`, a folder; `metadata`, `thumbnail` or `export`; or an artifact's,
                     *     `artifact`, `table`, `annotations` or `report`.
                     */
                    kind: string;
                    /** @description The bytes it takes, a folder's files in all. */
                    bytes: number;
                }[];
            };
            /**
             * @description Each of its files' path on the server, in the order it lists them. A folder's is where
             *     its own files' paths begin.
             */
            downloads: string[];
        }[];
        datasets_artifacts_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["datasets_artifacts_input"];
            output?: components["schemas"]["datasets_artifacts_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        /** @description A change to what the store holds. It says what to read again, not what that now is. */
        datasets_changed_data: {
            /** @description What happened. */
            what: "made" | "renamed" | "deleted" | "files";
            /** @description The project's name, a renamed one's new. */
            project: string;
            /** @description The dataset it happened to, or none if it happened to the project. */
            dataset?: string | null;
            /** @description For a result, the dataset it came from. */
            source?: string | null;
        };
        datasets_create_project_input: {
            name: string;
        };
        /** @description A project: a named folder of datasets. */
        datasets_create_project_output: {
            /** @description Its id. */
            id: string;
            /** @description Its name, which is also its folder's. */
            name: string;
            /**
             * Format: date-time
             * @description When it was made.
             */
            created: string;
            /**
             * @description How many datasets it has, those complete, their results aside (P4.08a).
             * @default 0
             */
            datasets: number;
        };
        datasets_create_project_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["datasets_create_project_input"];
            output?: components["schemas"]["datasets_create_project_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        datasets_delete_input: {
            id: string;
        };
        datasets_delete_output: null;
        datasets_delete_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["datasets_delete_input"];
            output?: components["schemas"]["datasets_delete_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        datasets_delete_project_input: {
            id: string;
        };
        datasets_delete_project_output: null;
        datasets_delete_project_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["datasets_delete_project_input"];
            output?: components["schemas"]["datasets_delete_project_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        datasets_export_input: {
            id: string;
            /** @description What an export writes: the store's formats, and a pyramid's deep zoom. */
            format: "ome_tiff" | "tiff" | "png" | "dzi";
            frame?: number | null;
            artifact?: string | null;
            look?: {
                /** @description The value shown as black. */
                black?: number | null;
                /** @description The value shown as white. */
                white?: number | null;
                /** @description The tone curve's γ, above 0: 1 is linear. */
                gamma?: number | null;
            } | null;
        };
        /** @description A job. */
        datasets_export_output: {
            /** @description Its id: a UUID v7, so ids sort by when their jobs were made. */
            id: string;
            /** @description Which runs it. */
            kind: "hardware" | "compute";
            /** @description What it does, such as `capture` or `autofocus`. */
            name: string;
            /** @description Where it stands. */
            state: "queued" | "running" | "succeeded" | "failed" | "cancelled";
            /** @description How far it has got, 0 to 1. */
            progress: number;
            /** @description What it is doing, or did last. */
            message: string;
            /** @description Its log, the latest lines. */
            log: {
                /**
                 * Format: date-time
                 * @description When it was written.
                 */
                time: string;
                /** @description What it says. */
                text: string;
            }[];
            /** @description Its result, once it has succeeded. */
            result?: unknown;
            /** @description Why it failed. */
            error?: string | null;
            /** @description Whether it has been asked to stop. */
            cancel_requested: boolean;
            /** @description The VRAM it asked for, bytes: compute jobs only. */
            vram: number;
            /**
             * Format: date-time
             * @description When it was submitted.
             */
            created: string;
            /** @description When it started. */
            started?: string | null;
            /** @description When it ended. */
            finished?: string | null;
        };
        datasets_export_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["datasets_export_input"];
            output?: components["schemas"]["datasets_export_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        datasets_frames_input: {
            id: string;
            from?: number | null;
            count?: number | null;
        };
        datasets_frames_output: {
            /** @description Its place in the dataset, from 0. */
            index: number;
            /** @description Its name, if the workflow that added it gave one. */
            name?: string | null;
            /** @description Its number, times, settings and where the stage was. */
            meta: {
                /** @description The frame's place in the camera's stream, from 0. */
                seq: number;
                /** @description When the first row's exposure started. */
                exposure_start: number;
                /** @description When the first row's exposure ended. */
                exposure_end: number;
                /**
                 * @description Whether the exposure's start and end were estimated, not stamped: a camera that times
                 *     no frame of its own has them from its arrival, less the readout, and less the exposure
                 *     (P5.03b, Q99). Absent in frames kept before, which read as stamped.
                 * @default false
                 */
                times_estimated: boolean;
                /**
                 * @description With a rolling shutter, the time from one row's start to the next's, in ms;
                 *     `null` for a global shutter.
                 */
                line_time?: number | null;
                /** @description The exposure the camera was set to, in ms. */
                exposure: number;
                /** @description The camera's gain. */
                gain: number;
                /** @description The camera's mode, as its driver numbers them. */
                mode: number;
                /** @description The binning. */
                binning: {
                    /** @description Across. */
                    x: number;
                    /** @description Down. */
                    y: number;
                };
                /** @description The region of the sensor read out. */
                roi: {
                    /** @description Its first column. */
                    x: number;
                    /** @description Its first row. */
                    y: number;
                    /** @description Its width in pixels. */
                    width: number;
                    /** @description Its height in pixels. */
                    height: number;
                };
                /** @description The black level, in the frame's sample units. */
                black_level: number;
                /** @description The objective fitted, by name. */
                objective?: string | null;
                /** @description The light's state. */
                light?: {
                    /** @description Whether it was on. */
                    on: boolean;
                    /** @description Its intensity, from 0 to 1. */
                    intensity: number;
                    /** @description Its colour temperature in kelvin, where the light reports one. */
                    colour_temperature_k?: number | null;
                } | null;
                /** @description The stage's position at the exposure's midpoint, where it is known. */
                position?: {
                    /** @description Along x. */
                    x: number;
                    /** @description Along y. */
                    y: number;
                    /** @description Along z, the focus axis. */
                    z: number;
                } | null;
                /**
                 * @description Where the stage truly was at the exposure's midpoint: the simulator's truth (P3.02e),
                 *     which no real camera knows. Its stage reports where it was sent.
                 */
                truth?: {
                    /** @description Along x. */
                    x: number;
                    /** @description Along y. */
                    y: number;
                    /** @description Along z, the focus axis. */
                    z: number;
                } | null;
                /** @description Frames the camera dropped just before this one. */
                dropped_before: number;
                /** @description What was done with its rows, in a dataset straightened (P5.06d): absent in any other. */
                straightened?: ({
                    /** @constant */
                    rows: "moved";
                } | {
                    /** @constant */
                    rows: "left";
                    /** @description Why. */
                    why: "small" | "blank" | "still" | "unlike" | "in_step" | "short";
                }) | null;
            };
            /** @description Its scalars and tables, by the recipe's output, for a result whose recipe gives some. */
            values?: unknown;
        }[];
        datasets_frames_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["datasets_frames_input"];
            output?: components["schemas"]["datasets_frames_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        datasets_get_input: {
            id: string;
        };
        /** @description A dataset, all of it but its frames, and what is recorded of each. */
        datasets_get_output: {
            /** @description It, as the index has it. */
            info: {
                /** @description Its id. */
                id: string;
                /** @description Its project's name. */
                project: string;
                /** @description Its name. */
                name: string;
                /** @description What made it. */
                kind: string;
                /**
                 * Format: date-time
                 * @description When it was made.
                 */
                created: string;
                /** @description Its frames. */
                frames: number;
                /** @description The bytes its files take. */
                bytes: number;
                /** @description Its folder, in the data root. */
                path: string;
                /** @description Whether it is complete: else it is being written. */
                complete: boolean;
                /** @description For a result, the dataset it was derived from. */
                source?: string | null;
            };
            /** @description Its files. */
            files: {
                /** @description Its path, in the dataset's folder. */
                path: string;
                /**
                 * @description What it is: `ome-zarr`, a folder; `metadata`, `thumbnail` or `export`; or an artifact's,
                 *     `artifact`, `table`, `annotations` or `report`.
                 */
                kind: string;
                /** @description The bytes it takes, a folder's files in all. */
                bytes: number;
            }[];
            /**
             * @description What it holds, and what it came from: its `metadata.json`, without its frames' part,
             *     which `frames` gives.
             */
            metadata: {
                /** @description Its id. */
                id: string;
                /**
                 * Format: date-time
                 * @description When it was made.
                 */
                created: string;
                /** @description What it holds. */
                spec: {
                    /** @description Its name, as people see it. */
                    name: string;
                    /** @description What made it, such as `capture` or `scan`. */
                    kind: string;
                    /** @description Its frames' format: raw Bayer, grey or RGB, 8 or 16 bits. */
                    format: {
                        /** @constant */
                        kind: "bayer8";
                        /** @description The mosaic's tile. */
                        pattern: "RGGB" | "GRBG" | "GBRG" | "BGGR";
                    } | {
                        /** @constant */
                        kind: "bayer16";
                        /** @description The mosaic's tile. */
                        pattern: "RGGB" | "GRBG" | "GBRG" | "BGGR";
                        /** @description How many bits the sensor gives, 1 to 16. */
                        significant_bits: number;
                    } | {
                        /** @constant */
                        kind: "mono8";
                    } | {
                        /** @constant */
                        kind: "mono16";
                    } | {
                        /** @constant */
                        kind: "rgb8";
                    } | {
                        /** @constant */
                        kind: "rgb16";
                    } | {
                        /** @constant */
                        kind: "rgba8";
                    } | {
                        /** @constant */
                        kind: "planar_f32";
                        /** @description How many planes, 1 or more. */
                        planes: number;
                    };
                    /** @description Its frames' width. */
                    width: number;
                    /** @description Their height. */
                    height: number;
                    /** @description The frames it will hold, at most. */
                    frames: number;
                    /** @description A pixel's size at the sample, µm. */
                    pixel_size_um: number;
                    /** @description The time between frames, s; 0 for a single one. */
                    interval_s: number;
                    /**
                     * @description The planes' step, µm, for a z-stack, its frames planes rising along z rather than in
                     *     time: `None`, or left out, for frames in time.
                     */
                    z_step_um?: number | null;
                    /** @description The instrument as it was: camera settings, objective, calibration and the like. */
                    instrument: unknown;
                };
                /** @description What it was derived from, for a result. */
                derived?: {
                    /** @description The dataset it came from. */
                    source: string;
                    /** @description Its provenance's key, which a run with the same recipe and inputs finds it by. */
                    key: string;
                    /** @description The recipe's output it holds. */
                    output: string;
                    /** @description Its provenance, whole: the recipe as it ran, its inputs, and where it ran. */
                    provenance: unknown;
                } | null;
                /** @description The dataset of the same frames as the camera gave them, for one straightened (P5.06d). */
                raw?: string | null;
            };
            /** @description Its thumbnail's path on the server. */
            thumbnail: string;
        };
        datasets_get_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["datasets_get_input"];
            output?: components["schemas"]["datasets_get_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        datasets_import_input: {
            project: string;
            upload: string;
            name?: string | null;
        };
        /** @description A job. */
        datasets_import_output: {
            /** @description Its id: a UUID v7, so ids sort by when their jobs were made. */
            id: string;
            /** @description Which runs it. */
            kind: "hardware" | "compute";
            /** @description What it does, such as `capture` or `autofocus`. */
            name: string;
            /** @description Where it stands. */
            state: "queued" | "running" | "succeeded" | "failed" | "cancelled";
            /** @description How far it has got, 0 to 1. */
            progress: number;
            /** @description What it is doing, or did last. */
            message: string;
            /** @description Its log, the latest lines. */
            log: {
                /**
                 * Format: date-time
                 * @description When it was written.
                 */
                time: string;
                /** @description What it says. */
                text: string;
            }[];
            /** @description Its result, once it has succeeded. */
            result?: unknown;
            /** @description Why it failed. */
            error?: string | null;
            /** @description Whether it has been asked to stop. */
            cancel_requested: boolean;
            /** @description The VRAM it asked for, bytes: compute jobs only. */
            vram: number;
            /**
             * Format: date-time
             * @description When it was submitted.
             */
            created: string;
            /** @description When it started. */
            started?: string | null;
            /** @description When it ended. */
            finished?: string | null;
        };
        datasets_import_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["datasets_import_input"];
            output?: components["schemas"]["datasets_import_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        datasets_list_input: {
            project: string;
        };
        datasets_list_output: {
            /** @description Its id. */
            id: string;
            /** @description Its project's name. */
            project: string;
            /** @description Its name. */
            name: string;
            /** @description What made it. */
            kind: string;
            /**
             * Format: date-time
             * @description When it was made.
             */
            created: string;
            /** @description Its frames. */
            frames: number;
            /** @description The bytes its files take. */
            bytes: number;
            /** @description Its folder, in the data root. */
            path: string;
            /** @description Whether it is complete: else it is being written. */
            complete: boolean;
            /** @description For a result, the dataset it was derived from. */
            source?: string | null;
        }[];
        datasets_list_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["datasets_list_input"];
            output?: components["schemas"]["datasets_list_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        datasets_projects_value: {
            /** @description Its id. */
            id: string;
            /** @description Its name, which is also its folder's. */
            name: string;
            /**
             * Format: date-time
             * @description When it was made.
             */
            created: string;
            /**
             * @description How many datasets it has, those complete, their results aside (P4.08a).
             * @default 0
             */
            datasets: number;
        }[];
        datasets_rename_input: {
            id: string;
            name: string;
        };
        /** @description A dataset, as the index has it. */
        datasets_rename_output: {
            /** @description Its id. */
            id: string;
            /** @description Its project's name. */
            project: string;
            /** @description Its name. */
            name: string;
            /** @description What made it. */
            kind: string;
            /**
             * Format: date-time
             * @description When it was made.
             */
            created: string;
            /** @description Its frames. */
            frames: number;
            /** @description The bytes its files take. */
            bytes: number;
            /** @description Its folder, in the data root. */
            path: string;
            /** @description Whether it is complete: else it is being written. */
            complete: boolean;
            /** @description For a result, the dataset it was derived from. */
            source?: string | null;
        };
        datasets_rename_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["datasets_rename_input"];
            output?: components["schemas"]["datasets_rename_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        datasets_rename_project_input: {
            id: string;
            name: string;
        };
        /** @description A project: a named folder of datasets. */
        datasets_rename_project_output: {
            /** @description Its id. */
            id: string;
            /** @description Its name, which is also its folder's. */
            name: string;
            /**
             * Format: date-time
             * @description When it was made.
             */
            created: string;
            /**
             * @description How many datasets it has, those complete, their results aside (P4.08a).
             * @default 0
             */
            datasets: number;
        };
        datasets_rename_project_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["datasets_rename_project_input"];
            output?: components["schemas"]["datasets_rename_project_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        autofocus_autofocus_input: {
            measure?: ("brenner" | "laplacian_variance" | "normalised_variance" | "tenengrad") | null;
            options?: {
                /**
                 * @description The coarse sweep's reach either side of the start.
                 * @default 8
                 */
                range: number;
                /**
                 * @description The coarse sweep's step.
                 * @default 1
                 */
                coarse_step: number;
                /**
                 * @description The fine sweep's reach either side of the coarse peak.
                 * @default 2
                 */
                fine_range: number;
                /**
                 * @description The fine sweep's step.
                 * @default 0.5
                 */
                fine_step: number;
                /**
                 * @description How far below a sweep's first position, or the focus, the stage goes before moving up
                 *     to it, µm: more than the stage's backlash.
                 * @default 10
                 */
                take_up_um: number;
                /**
                 * @description How far above the coarse sweep's median its peak must rise to be a focus, as a
                 *     fraction.
                 * @default 0.05
                 */
                min_contrast: number;
            } | null;
        };
        /** @description A job. */
        autofocus_autofocus_output: {
            /** @description Its id: a UUID v7, so ids sort by when their jobs were made. */
            id: string;
            /** @description Which runs it. */
            kind: "hardware" | "compute";
            /** @description What it does, such as `capture` or `autofocus`. */
            name: string;
            /** @description Where it stands. */
            state: "queued" | "running" | "succeeded" | "failed" | "cancelled";
            /** @description How far it has got, 0 to 1. */
            progress: number;
            /** @description What it is doing, or did last. */
            message: string;
            /** @description Its log, the latest lines. */
            log: {
                /**
                 * Format: date-time
                 * @description When it was written.
                 */
                time: string;
                /** @description What it says. */
                text: string;
            }[];
            /** @description Its result, once it has succeeded. */
            result?: unknown;
            /** @description Why it failed. */
            error?: string | null;
            /** @description Whether it has been asked to stop. */
            cancel_requested: boolean;
            /** @description The VRAM it asked for, bytes: compute jobs only. */
            vram: number;
            /**
             * Format: date-time
             * @description When it was submitted.
             */
            created: string;
            /** @description When it started. */
            started?: string | null;
            /** @description When it ended. */
            finished?: string | null;
        };
        autofocus_autofocus_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["autofocus_autofocus_input"];
            output?: components["schemas"]["autofocus_autofocus_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        autofocus_last_value: {
            /** @description The search: the focus, or why there is none, and its curve. */
            focus: {
                /**
                 * @description The focus, µm, where the stage is now; `None` if it found none, and the stage is back
                 *     at `start`.
                 */
                z?: number | null;
                /** @description Why it found none. */
                why_not?: string | null;
                /** @description Where it started, µm. */
                start: number;
                /** @description The depth of field its distances were in, µm. */
                depth_of_field: number;
                /** @description How far the coarse peak rose above the coarse sweep's median, as a fraction. */
                contrast: number;
                /** @description Each position measured, in the order taken. */
                curve: {
                    /** @description The stage's z, µm, as it reported it. */
                    z: number;
                    /** @description The measure there. */
                    value: number;
                    /** @description Its sweep. */
                    sweep: "coarse" | "fine";
                }[];
            };
            /** @description The measure it used. */
            measure: "brenner" | "laplacian_variance" | "normalised_variance" | "tenengrad";
            /** @description The objective it focused. */
            objective: string;
            /** @description How long it took, s. */
            seconds: number;
        } | null;
        scan_last_value: {
            /** @description The dataset it made: straightened, if that was asked. */
            dataset: {
                /** @description Its id. */
                id: string;
                /** @description Its project's name. */
                project: string;
                /** @description Its name. */
                name: string;
                /** @description What made it. */
                kind: string;
                /**
                 * Format: date-time
                 * @description When it was made.
                 */
                created: string;
                /** @description Its frames. */
                frames: number;
                /** @description The bytes its files take. */
                bytes: number;
                /** @description Its folder, in the data root. */
                path: string;
                /** @description Whether it is complete: else it is being written. */
                complete: boolean;
                /** @description For a result, the dataset it was derived from. */
                source?: string | null;
            };
            /** @description What straightening did, and the raw's dataset, if it was asked. */
            straightened?: {
                /** @description The dataset of the frames as the camera gave them. */
                raw: {
                    /** @description Its id. */
                    id: string;
                    /** @description Its project's name. */
                    project: string;
                    /** @description Its name. */
                    name: string;
                    /** @description What made it. */
                    kind: string;
                    /**
                     * Format: date-time
                     * @description When it was made.
                     */
                    created: string;
                    /** @description Its frames. */
                    frames: number;
                    /** @description The bytes its files take. */
                    bytes: number;
                    /** @description Its folder, in the data root. */
                    path: string;
                    /** @description Whether it is complete: else it is being written. */
                    complete: boolean;
                    /** @description For a result, the dataset it was derived from. */
                    source?: string | null;
                };
                /** @description The frames whose rows were moved back. */
                moved: number;
                /** @description The frames left as they came, their metadata saying why. */
                left: number;
            } | null;
            /** @description Its plan. */
            plan: {
                /** @description What it covers. */
                pattern: {
                    /** @constant */
                    kind: "snake";
                    /** @description One corner's x, µm. */
                    x0: number;
                    /** @description Its y, µm. */
                    y0: number;
                    /** @description The opposite corner's x, µm. */
                    x1: number;
                    /** @description Its y, µm. */
                    y1: number;
                    /** @description What neighbouring tiles share, a fraction of the field: 0 to 0.5. */
                    overlap: number;
                } | {
                    /** @constant */
                    kind: "z_range";
                    /** @description One end, µm. */
                    from: number;
                    /** @description The other, µm. */
                    to: number;
                    /** @description The step, µm. */
                    step: number;
                } | {
                    /** @constant */
                    kind: "z_around";
                    /** @description How many. */
                    planes: number;
                    /** @description The step, µm. */
                    step: number;
                };
                /** @description Each position, in order. */
                positions: {
                    /** @description Along x. */
                    x: number;
                    /** @description Along y. */
                    y: number;
                    /** @description Along z, the focus axis. */
                    z: number;
                }[];
                /** @description Tiles across and down for a snake; 1 by the planes for a z-scan. */
                grid: number[];
                /** @description The field of view at the sample, µm, across and down. */
                field: number[];
                /** @description The estimated time, s. */
                estimate_s: number;
                /** @description What it is made of, beyond the moves. */
                timing: {
                    /** @description From a move's end to the stage's report that it is still, ms. */
                    report_ms: number;
                    /** @description The settle after it, ms. */
                    settle_ms: number;
                    /** @description A frame at full resolution, ms. */
                    frame_ms: number;
                    /** @description Writing a frame, ms, overlapped with the next position's move and frame. */
                    write_ms: number;
                    /** @description The switch to full resolution and back, ms. */
                    switch_ms: number;
                    /** @description An autofocus, ms. */
                    autofocus_ms: number;
                };
            };
            /** @description Each tile, as taken. */
            tiles: {
                /** @description Where the plan put it; at the last autofocus's z, after one. */
                planned: {
                    /** @description Along x. */
                    x: number;
                    /** @description Along y. */
                    y: number;
                    /** @description Along z, the focus axis. */
                    z: number;
                };
                /** @description Where the stage said it was, still, through the frame's exposure. */
                recorded: {
                    /** @description Along x. */
                    x: number;
                    /** @description Along y. */
                    y: number;
                    /** @description Along z, the focus axis. */
                    z: number;
                };
                /** @description Where the camera says it was, if it knows: the simulator's truth. */
                truth?: {
                    /** @description Along x. */
                    x: number;
                    /** @description Along y. */
                    y: number;
                    /** @description Along z, the focus axis. */
                    z: number;
                } | null;
                /** @description When the stage reported itself still, by its clock. */
                still_at: number;
                /** @description When the frame's exposure started. */
                exposure_start: number;
            }[];
            /** @description How long it took, s. */
            seconds: number;
        } | null;
        /**
         * @description Represent the input of an action that never takes parameters.
         *
         *     This may be either an empty dictionary or ``None``.
         */
        scan_pause_input: Record<string, never> | null;
        scan_pause_output: null;
        scan_pause_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["scan_pause_input"];
            output?: components["schemas"]["scan_pause_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        scan_plan_value: {
            /** @description What it covers. */
            pattern: {
                /** @constant */
                kind: "snake";
                /** @description One corner's x, µm. */
                x0: number;
                /** @description Its y, µm. */
                y0: number;
                /** @description The opposite corner's x, µm. */
                x1: number;
                /** @description Its y, µm. */
                y1: number;
                /** @description What neighbouring tiles share, a fraction of the field: 0 to 0.5. */
                overlap: number;
            } | {
                /** @constant */
                kind: "z_range";
                /** @description One end, µm. */
                from: number;
                /** @description The other, µm. */
                to: number;
                /** @description The step, µm. */
                step: number;
            } | {
                /** @constant */
                kind: "z_around";
                /** @description How many. */
                planes: number;
                /** @description The step, µm. */
                step: number;
            };
            /** @description Each position, in order. */
            positions: {
                /** @description Along x. */
                x: number;
                /** @description Along y. */
                y: number;
                /** @description Along z, the focus axis. */
                z: number;
            }[];
            /** @description Tiles across and down for a snake; 1 by the planes for a z-scan. */
            grid: number[];
            /** @description The field of view at the sample, µm, across and down. */
            field: number[];
            /** @description The estimated time, s. */
            estimate_s: number;
            /** @description What it is made of, beyond the moves. */
            timing: {
                /** @description From a move's end to the stage's report that it is still, ms. */
                report_ms: number;
                /** @description The settle after it, ms. */
                settle_ms: number;
                /** @description A frame at full resolution, ms. */
                frame_ms: number;
                /** @description Writing a frame, ms, overlapped with the next position's move and frame. */
                write_ms: number;
                /** @description The switch to full resolution and back, ms. */
                switch_ms: number;
                /** @description An autofocus, ms. */
                autofocus_ms: number;
            };
        } | null;
        scan_preview_input: {
            /** @description What a scan covers. */
            pattern: {
                /** @constant */
                kind: "snake";
                /** @description One corner's x, µm. */
                x0: number;
                /** @description Its y, µm. */
                y0: number;
                /** @description The opposite corner's x, µm. */
                x1: number;
                /** @description Its y, µm. */
                y1: number;
                /** @description What neighbouring tiles share, a fraction of the field: 0 to 0.5. */
                overlap: number;
            } | {
                /** @constant */
                kind: "z_range";
                /** @description One end, µm. */
                from: number;
                /** @description The other, µm. */
                to: number;
                /** @description The step, µm. */
                step: number;
            } | {
                /** @constant */
                kind: "z_around";
                /** @description How many. */
                planes: number;
                /** @description The step, µm. */
                step: number;
            };
            autofocus?: ({
                /** @constant */
                at: "never";
            } | {
                /** @constant */
                at: "first";
            } | {
                /** @constant */
                at: "every";
                /** @description How many tiles apart. */
                tiles: number;
            }) | null;
            settle_ms?: number | null;
            exposure_ms?: number | null;
            write_mb_s?: number | null;
            straighten?: boolean | null;
        };
        /** @description A plan: the positions, in the order taken, and what it will take. */
        scan_preview_output: {
            /** @description What it covers. */
            pattern: {
                /** @constant */
                kind: "snake";
                /** @description One corner's x, µm. */
                x0: number;
                /** @description Its y, µm. */
                y0: number;
                /** @description The opposite corner's x, µm. */
                x1: number;
                /** @description Its y, µm. */
                y1: number;
                /** @description What neighbouring tiles share, a fraction of the field: 0 to 0.5. */
                overlap: number;
            } | {
                /** @constant */
                kind: "z_range";
                /** @description One end, µm. */
                from: number;
                /** @description The other, µm. */
                to: number;
                /** @description The step, µm. */
                step: number;
            } | {
                /** @constant */
                kind: "z_around";
                /** @description How many. */
                planes: number;
                /** @description The step, µm. */
                step: number;
            };
            /** @description Each position, in order. */
            positions: {
                /** @description Along x. */
                x: number;
                /** @description Along y. */
                y: number;
                /** @description Along z, the focus axis. */
                z: number;
            }[];
            /** @description Tiles across and down for a snake; 1 by the planes for a z-scan. */
            grid: number[];
            /** @description The field of view at the sample, µm, across and down. */
            field: number[];
            /** @description The estimated time, s. */
            estimate_s: number;
            /** @description What it is made of, beyond the moves. */
            timing: {
                /** @description From a move's end to the stage's report that it is still, ms. */
                report_ms: number;
                /** @description The settle after it, ms. */
                settle_ms: number;
                /** @description A frame at full resolution, ms. */
                frame_ms: number;
                /** @description Writing a frame, ms, overlapped with the next position's move and frame. */
                write_ms: number;
                /** @description The switch to full resolution and back, ms. */
                switch_ms: number;
                /** @description An autofocus, ms. */
                autofocus_ms: number;
            };
        };
        scan_preview_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["scan_preview_input"];
            output?: components["schemas"]["scan_preview_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        /** @description How far the running scan has got. */
        scan_progress_data: {
            /** @description Its job. */
            job: string;
            /** @description How much of it is done, 0 to 1. */
            done: number;
            /** @description What it is doing: `tile 3 of 25`, an autofocus at a tile, `paused`, `written`. */
            message: string;
            /**
             * @description The tile, or plane, it is at, or takes next once resumed: `null` before its first, and
             *     once its last is taken.
             */
            tile?: {
                /** @description Its place in the plan's positions, from 0: those before it are taken. */
                index: number;
                /** @description How many the plan has. */
                of: number;
                /** @description Where it is to be taken: the plan's place, at the last autofocus's z, after one. */
                planned: {
                    /** @description Along x. */
                    x: number;
                    /** @description Along y. */
                    y: number;
                    /** @description Along z, the focus axis. */
                    z: number;
                };
            } | null;
            /** @description Whether it is paused, or will be at its next position. */
            paused: boolean;
        };
        /**
         * @description Represent the input of an action that never takes parameters.
         *
         *     This may be either an empty dictionary or ``None``.
         */
        scan_resume_input: Record<string, never> | null;
        scan_resume_output: null;
        scan_resume_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["scan_resume_input"];
            output?: components["schemas"]["scan_resume_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        scan_running_value: {
            /** @description Its job. */
            job: string;
            /** @description How much of it is done, 0 to 1. */
            done: number;
            /** @description What it is doing: `tile 3 of 25`, an autofocus at a tile, `paused`, `written`. */
            message: string;
            /**
             * @description The tile, or plane, it is at, or takes next once resumed: `null` before its first, and
             *     once its last is taken.
             */
            tile?: {
                /** @description Its place in the plan's positions, from 0: those before it are taken. */
                index: number;
                /** @description How many the plan has. */
                of: number;
                /** @description Where it is to be taken: the plan's place, at the last autofocus's z, after one. */
                planned: {
                    /** @description Along x. */
                    x: number;
                    /** @description Along y. */
                    y: number;
                    /** @description Along z, the focus axis. */
                    z: number;
                };
            } | null;
            /** @description Whether it is paused, or will be at its next position. */
            paused: boolean;
        } | null;
        scan_scan_input: {
            project: string;
            name: string;
            /** @description What a scan covers. */
            pattern: {
                /** @constant */
                kind: "snake";
                /** @description One corner's x, µm. */
                x0: number;
                /** @description Its y, µm. */
                y0: number;
                /** @description The opposite corner's x, µm. */
                x1: number;
                /** @description Its y, µm. */
                y1: number;
                /** @description What neighbouring tiles share, a fraction of the field: 0 to 0.5. */
                overlap: number;
            } | {
                /** @constant */
                kind: "z_range";
                /** @description One end, µm. */
                from: number;
                /** @description The other, µm. */
                to: number;
                /** @description The step, µm. */
                step: number;
            } | {
                /** @constant */
                kind: "z_around";
                /** @description How many. */
                planes: number;
                /** @description The step, µm. */
                step: number;
            };
            autofocus?: ({
                /** @constant */
                at: "never";
            } | {
                /** @constant */
                at: "first";
            } | {
                /** @constant */
                at: "every";
                /** @description How many tiles apart. */
                tiles: number;
            }) | null;
            settle_ms?: number | null;
            exposure_ms?: number | null;
            write_mb_s?: number | null;
            straighten?: boolean | null;
        };
        /** @description A job. */
        scan_scan_output: {
            /** @description Its id: a UUID v7, so ids sort by when their jobs were made. */
            id: string;
            /** @description Which runs it. */
            kind: "hardware" | "compute";
            /** @description What it does, such as `capture` or `autofocus`. */
            name: string;
            /** @description Where it stands. */
            state: "queued" | "running" | "succeeded" | "failed" | "cancelled";
            /** @description How far it has got, 0 to 1. */
            progress: number;
            /** @description What it is doing, or did last. */
            message: string;
            /** @description Its log, the latest lines. */
            log: {
                /**
                 * Format: date-time
                 * @description When it was written.
                 */
                time: string;
                /** @description What it says. */
                text: string;
            }[];
            /** @description Its result, once it has succeeded. */
            result?: unknown;
            /** @description Why it failed. */
            error?: string | null;
            /** @description Whether it has been asked to stop. */
            cancel_requested: boolean;
            /** @description The VRAM it asked for, bytes: compute jobs only. */
            vram: number;
            /**
             * Format: date-time
             * @description When it was submitted.
             */
            created: string;
            /** @description When it started. */
            started?: string | null;
            /** @description When it ended. */
            finished?: string | null;
        };
        scan_scan_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["scan_scan_input"];
            output?: components["schemas"]["scan_scan_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        calibration_choose_input: {
            objective: string;
            version?: number | null;
        };
        calibration_choose_output: {
            /** @description The objective's name in the catalogue. */
            objective: string;
            /** @description The version, from 1. */
            version: number;
            /**
             * Format: date-time
             * @description When it was made.
             */
            created: string;
            /** @description Its master darks. */
            darks: {
                /** @description Its exposure, ms. */
                exposure_ms: number;
                /** @description Its gain. */
                gain: number;
                /** @description Its mode. */
                mode: number;
                /** @description Its binning. */
                binning: {
                    /** @description Across. */
                    x: number;
                    /** @description Down. */
                    y: number;
                };
                /** @description Its file. */
                file: {
                    /** @description Its sites in a row. */
                    width: number;
                    /** @description Its rows. */
                    height: number;
                    /** @description Its first 2 × 2 tile. */
                    pattern: "RGGB" | "GRBG" | "GBRG" | "BGGR";
                    /** @description Its significant bits. */
                    significant_bits: number;
                    /** @description The version whose folder holds it. */
                    version: number;
                    /** @description Its number in that folder. */
                    number: number;
                };
                /** @description How it was measured. */
                measured: {
                    /**
                     * Format: date-time
                     * @description When.
                     */
                    at: string;
                    /** @description The version that measured it. */
                    version: number;
                    /** @description What its routine found, as it said. */
                    report: unknown;
                };
            }[];
            /** @description Its master flat. */
            flat?: {
                /** @description Its file. */
                file: {
                    /** @description Its sites in a row. */
                    width: number;
                    /** @description Its rows. */
                    height: number;
                    /** @description Its first 2 × 2 tile. */
                    pattern: "RGGB" | "GRBG" | "GBRG" | "BGGR";
                    /** @description Its significant bits. */
                    significant_bits: number;
                    /** @description The version whose folder holds it. */
                    version: number;
                    /** @description Its number in that folder. */
                    number: number;
                };
                /** @description How it was measured. */
                measured: {
                    /**
                     * Format: date-time
                     * @description When.
                     */
                    at: string;
                    /** @description The version that measured it. */
                    version: number;
                    /** @description What its routine found, as it said. */
                    report: unknown;
                };
            } | null;
            /** @description The camera against the stage. */
            geometry?: {
                /** @description A sensor pixel at the sample, µm, unbinned. */
                pixel_um: number;
                /** @description The sensor's rows against the stage's x axis, degrees, counterclockwise. */
                angle_deg: number;
                /** @description The camera-to-stage affine, row by row, µm a sensor pixel from the sensor's middle. */
                camera_to_stage: number[][];
                /**
                 * @description The checkerboard the pixel was found on, without moves (P5.04b): the angle is then 0
                 *     and the affine the pixel's, as without a geometry, the camera's rotation against the
                 *     stage not measured. None where the stage's moves found them, and in sets before.
                 */
                checkerboard?: {
                    /** @description The side of one of its squares, µm. */
                    pitch_um: number;
                    /** @description Its two diagonals' periods, the frame's pixels. */
                    periods_px: number[];
                    /** @description Its squares' edges against the sensor's rows, degrees, from +x towards +y. */
                    board_angle_deg: number;
                } | null;
                /** @description How it was measured. */
                measured: {
                    /**
                     * Format: date-time
                     * @description When.
                     */
                    at: string;
                    /** @description The version that measured it. */
                    version: number;
                    /** @description What its routine found, as it said. */
                    report: unknown;
                };
            } | null;
            /** @description White balance and the colour matrix. */
            colour?: {
                /** @description Red's, green's and blue's gains. */
                white_balance: number[];
                /** @description The matrix from the white-balanced colours to linear sRGB, row by row. */
                ccm: number[][];
                /** @description Its mean error over the chart, ΔE00. */
                error: number;
                /** @description How it was measured. */
                measured: {
                    /**
                     * Format: date-time
                     * @description When.
                     */
                    at: string;
                    /** @description The version that measured it. */
                    version: number;
                    /** @description What its routine found, as it said. */
                    report: unknown;
                };
            } | null;
        } | null;
        calibration_choose_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["calibration_choose_input"];
            output?: components["schemas"]["calibration_choose_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        calibration_colour_input: {
            measured_um?: number | null;
        };
        /** @description A job. */
        calibration_colour_output: {
            /** @description Its id: a UUID v7, so ids sort by when their jobs were made. */
            id: string;
            /** @description Which runs it. */
            kind: "hardware" | "compute";
            /** @description What it does, such as `capture` or `autofocus`. */
            name: string;
            /** @description Where it stands. */
            state: "queued" | "running" | "succeeded" | "failed" | "cancelled";
            /** @description How far it has got, 0 to 1. */
            progress: number;
            /** @description What it is doing, or did last. */
            message: string;
            /** @description Its log, the latest lines. */
            log: {
                /**
                 * Format: date-time
                 * @description When it was written.
                 */
                time: string;
                /** @description What it says. */
                text: string;
            }[];
            /** @description Its result, once it has succeeded. */
            result?: unknown;
            /** @description Why it failed. */
            error?: string | null;
            /** @description Whether it has been asked to stop. */
            cancel_requested: boolean;
            /** @description The VRAM it asked for, bytes: compute jobs only. */
            vram: number;
            /**
             * Format: date-time
             * @description When it was submitted.
             */
            created: string;
            /** @description When it started. */
            started?: string | null;
            /** @description When it ended. */
            finished?: string | null;
        };
        calibration_colour_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["calibration_colour_input"];
            output?: components["schemas"]["calibration_colour_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        calibration_current_value: {
            /** @description The objective's name in the catalogue. */
            objective: string;
            /** @description The version, from 1. */
            version: number;
            /**
             * Format: date-time
             * @description When it was made.
             */
            created: string;
            /** @description Its master darks. */
            darks: {
                /** @description Its exposure, ms. */
                exposure_ms: number;
                /** @description Its gain. */
                gain: number;
                /** @description Its mode. */
                mode: number;
                /** @description Its binning. */
                binning: {
                    /** @description Across. */
                    x: number;
                    /** @description Down. */
                    y: number;
                };
                /** @description Its file. */
                file: {
                    /** @description Its sites in a row. */
                    width: number;
                    /** @description Its rows. */
                    height: number;
                    /** @description Its first 2 × 2 tile. */
                    pattern: "RGGB" | "GRBG" | "GBRG" | "BGGR";
                    /** @description Its significant bits. */
                    significant_bits: number;
                    /** @description The version whose folder holds it. */
                    version: number;
                    /** @description Its number in that folder. */
                    number: number;
                };
                /** @description How it was measured. */
                measured: {
                    /**
                     * Format: date-time
                     * @description When.
                     */
                    at: string;
                    /** @description The version that measured it. */
                    version: number;
                    /** @description What its routine found, as it said. */
                    report: unknown;
                };
            }[];
            /** @description Its master flat. */
            flat?: {
                /** @description Its file. */
                file: {
                    /** @description Its sites in a row. */
                    width: number;
                    /** @description Its rows. */
                    height: number;
                    /** @description Its first 2 × 2 tile. */
                    pattern: "RGGB" | "GRBG" | "GBRG" | "BGGR";
                    /** @description Its significant bits. */
                    significant_bits: number;
                    /** @description The version whose folder holds it. */
                    version: number;
                    /** @description Its number in that folder. */
                    number: number;
                };
                /** @description How it was measured. */
                measured: {
                    /**
                     * Format: date-time
                     * @description When.
                     */
                    at: string;
                    /** @description The version that measured it. */
                    version: number;
                    /** @description What its routine found, as it said. */
                    report: unknown;
                };
            } | null;
            /** @description The camera against the stage. */
            geometry?: {
                /** @description A sensor pixel at the sample, µm, unbinned. */
                pixel_um: number;
                /** @description The sensor's rows against the stage's x axis, degrees, counterclockwise. */
                angle_deg: number;
                /** @description The camera-to-stage affine, row by row, µm a sensor pixel from the sensor's middle. */
                camera_to_stage: number[][];
                /**
                 * @description The checkerboard the pixel was found on, without moves (P5.04b): the angle is then 0
                 *     and the affine the pixel's, as without a geometry, the camera's rotation against the
                 *     stage not measured. None where the stage's moves found them, and in sets before.
                 */
                checkerboard?: {
                    /** @description The side of one of its squares, µm. */
                    pitch_um: number;
                    /** @description Its two diagonals' periods, the frame's pixels. */
                    periods_px: number[];
                    /** @description Its squares' edges against the sensor's rows, degrees, from +x towards +y. */
                    board_angle_deg: number;
                } | null;
                /** @description How it was measured. */
                measured: {
                    /**
                     * Format: date-time
                     * @description When.
                     */
                    at: string;
                    /** @description The version that measured it. */
                    version: number;
                    /** @description What its routine found, as it said. */
                    report: unknown;
                };
            } | null;
            /** @description White balance and the colour matrix. */
            colour?: {
                /** @description Red's, green's and blue's gains. */
                white_balance: number[];
                /** @description The matrix from the white-balanced colours to linear sRGB, row by row. */
                ccm: number[][];
                /** @description Its mean error over the chart, ΔE00. */
                error: number;
                /** @description How it was measured. */
                measured: {
                    /**
                     * Format: date-time
                     * @description When.
                     */
                    at: string;
                    /** @description The version that measured it. */
                    version: number;
                    /** @description What its routine found, as it said. */
                    report: unknown;
                };
            } | null;
        } | null;
        calibration_dark_input: {
            frames?: number | null;
            configurations?: {
                /** @description The mode, by its number. */
                mode: number;
                /** @description The bit depth, one the mode offers. */
                bit_depth: number;
                /** @description The binning. */
                binning: {
                    /** @description Across. */
                    x: number;
                    /** @description Down. */
                    y: number;
                };
                /** @description The region of the sensor read out, before binning; the whole sensor when `None`. */
                roi?: {
                    /** @description Its first column. */
                    x: number;
                    /** @description Its first row. */
                    y: number;
                    /** @description Its width in pixels. */
                    width: number;
                    /** @description Its height in pixels. */
                    height: number;
                } | null;
                /** @description The exposure, in ms. */
                exposure: number;
                /** @description The gain. */
                gain: number;
                /** @description What starts each frame. */
                trigger: "free_run" | "software" | "external";
            }[] | null;
        };
        /** @description A job. */
        calibration_dark_output: {
            /** @description Its id: a UUID v7, so ids sort by when their jobs were made. */
            id: string;
            /** @description Which runs it. */
            kind: "hardware" | "compute";
            /** @description What it does, such as `capture` or `autofocus`. */
            name: string;
            /** @description Where it stands. */
            state: "queued" | "running" | "succeeded" | "failed" | "cancelled";
            /** @description How far it has got, 0 to 1. */
            progress: number;
            /** @description What it is doing, or did last. */
            message: string;
            /** @description Its log, the latest lines. */
            log: {
                /**
                 * Format: date-time
                 * @description When it was written.
                 */
                time: string;
                /** @description What it says. */
                text: string;
            }[];
            /** @description Its result, once it has succeeded. */
            result?: unknown;
            /** @description Why it failed. */
            error?: string | null;
            /** @description Whether it has been asked to stop. */
            cancel_requested: boolean;
            /** @description The VRAM it asked for, bytes: compute jobs only. */
            vram: number;
            /**
             * Format: date-time
             * @description When it was submitted.
             */
            created: string;
            /** @description When it started. */
            started?: string | null;
            /** @description When it ended. */
            finished?: string | null;
        };
        calibration_dark_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["calibration_dark_input"];
            output?: components["schemas"]["calibration_dark_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        calibration_flat_input: {
            frames?: number | null;
            defocus?: number | null;
            places?: ("stage" | "first" | "second") | null;
        };
        /** @description A job. */
        calibration_flat_output: {
            /** @description Its id: a UUID v7, so ids sort by when their jobs were made. */
            id: string;
            /** @description Which runs it. */
            kind: "hardware" | "compute";
            /** @description What it does, such as `capture` or `autofocus`. */
            name: string;
            /** @description Where it stands. */
            state: "queued" | "running" | "succeeded" | "failed" | "cancelled";
            /** @description How far it has got, 0 to 1. */
            progress: number;
            /** @description What it is doing, or did last. */
            message: string;
            /** @description Its log, the latest lines. */
            log: {
                /**
                 * Format: date-time
                 * @description When it was written.
                 */
                time: string;
                /** @description What it says. */
                text: string;
            }[];
            /** @description Its result, once it has succeeded. */
            result?: unknown;
            /** @description Why it failed. */
            error?: string | null;
            /** @description Whether it has been asked to stop. */
            cancel_requested: boolean;
            /** @description The VRAM it asked for, bytes: compute jobs only. */
            vram: number;
            /**
             * Format: date-time
             * @description When it was submitted.
             */
            created: string;
            /** @description When it started. */
            started?: string | null;
            /** @description When it ended. */
            finished?: string | null;
        };
        calibration_flat_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["calibration_flat_input"];
            output?: components["schemas"]["calibration_flat_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        calibration_pixel_size_input: {
            distance_um?: number | null;
            pitch_um?: number | null;
        };
        /** @description A job. */
        calibration_pixel_size_output: {
            /** @description Its id: a UUID v7, so ids sort by when their jobs were made. */
            id: string;
            /** @description Which runs it. */
            kind: "hardware" | "compute";
            /** @description What it does, such as `capture` or `autofocus`. */
            name: string;
            /** @description Where it stands. */
            state: "queued" | "running" | "succeeded" | "failed" | "cancelled";
            /** @description How far it has got, 0 to 1. */
            progress: number;
            /** @description What it is doing, or did last. */
            message: string;
            /** @description Its log, the latest lines. */
            log: {
                /**
                 * Format: date-time
                 * @description When it was written.
                 */
                time: string;
                /** @description What it says. */
                text: string;
            }[];
            /** @description Its result, once it has succeeded. */
            result?: unknown;
            /** @description Why it failed. */
            error?: string | null;
            /** @description Whether it has been asked to stop. */
            cancel_requested: boolean;
            /** @description The VRAM it asked for, bytes: compute jobs only. */
            vram: number;
            /**
             * Format: date-time
             * @description When it was submitted.
             */
            created: string;
            /** @description When it started. */
            started?: string | null;
            /** @description When it ended. */
            finished?: string | null;
        };
        calibration_pixel_size_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["calibration_pixel_size_input"];
            output?: components["schemas"]["calibration_pixel_size_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        calibration_sets_value: {
            /** @description The objective's name in the catalogue. */
            objective: string;
            /** @description The version, from 1. */
            version: number;
            /**
             * Format: date-time
             * @description When it was made.
             */
            created: string;
            /** @description Its master darks. */
            darks: {
                /** @description Its exposure, ms. */
                exposure_ms: number;
                /** @description Its gain. */
                gain: number;
                /** @description Its mode. */
                mode: number;
                /** @description Its binning. */
                binning: {
                    /** @description Across. */
                    x: number;
                    /** @description Down. */
                    y: number;
                };
                /** @description Its file. */
                file: {
                    /** @description Its sites in a row. */
                    width: number;
                    /** @description Its rows. */
                    height: number;
                    /** @description Its first 2 × 2 tile. */
                    pattern: "RGGB" | "GRBG" | "GBRG" | "BGGR";
                    /** @description Its significant bits. */
                    significant_bits: number;
                    /** @description The version whose folder holds it. */
                    version: number;
                    /** @description Its number in that folder. */
                    number: number;
                };
                /** @description How it was measured. */
                measured: {
                    /**
                     * Format: date-time
                     * @description When.
                     */
                    at: string;
                    /** @description The version that measured it. */
                    version: number;
                    /** @description What its routine found, as it said. */
                    report: unknown;
                };
            }[];
            /** @description Its master flat. */
            flat?: {
                /** @description Its file. */
                file: {
                    /** @description Its sites in a row. */
                    width: number;
                    /** @description Its rows. */
                    height: number;
                    /** @description Its first 2 × 2 tile. */
                    pattern: "RGGB" | "GRBG" | "GBRG" | "BGGR";
                    /** @description Its significant bits. */
                    significant_bits: number;
                    /** @description The version whose folder holds it. */
                    version: number;
                    /** @description Its number in that folder. */
                    number: number;
                };
                /** @description How it was measured. */
                measured: {
                    /**
                     * Format: date-time
                     * @description When.
                     */
                    at: string;
                    /** @description The version that measured it. */
                    version: number;
                    /** @description What its routine found, as it said. */
                    report: unknown;
                };
            } | null;
            /** @description The camera against the stage. */
            geometry?: {
                /** @description A sensor pixel at the sample, µm, unbinned. */
                pixel_um: number;
                /** @description The sensor's rows against the stage's x axis, degrees, counterclockwise. */
                angle_deg: number;
                /** @description The camera-to-stage affine, row by row, µm a sensor pixel from the sensor's middle. */
                camera_to_stage: number[][];
                /**
                 * @description The checkerboard the pixel was found on, without moves (P5.04b): the angle is then 0
                 *     and the affine the pixel's, as without a geometry, the camera's rotation against the
                 *     stage not measured. None where the stage's moves found them, and in sets before.
                 */
                checkerboard?: {
                    /** @description The side of one of its squares, µm. */
                    pitch_um: number;
                    /** @description Its two diagonals' periods, the frame's pixels. */
                    periods_px: number[];
                    /** @description Its squares' edges against the sensor's rows, degrees, from +x towards +y. */
                    board_angle_deg: number;
                } | null;
                /** @description How it was measured. */
                measured: {
                    /**
                     * Format: date-time
                     * @description When.
                     */
                    at: string;
                    /** @description The version that measured it. */
                    version: number;
                    /** @description What its routine found, as it said. */
                    report: unknown;
                };
            } | null;
            /** @description White balance and the colour matrix. */
            colour?: {
                /** @description Red's, green's and blue's gains. */
                white_balance: number[];
                /** @description The matrix from the white-balanced colours to linear sRGB, row by row. */
                ccm: number[][];
                /** @description Its mean error over the chart, ΔE00. */
                error: number;
                /** @description How it was measured. */
                measured: {
                    /**
                     * Format: date-time
                     * @description When.
                     */
                    at: string;
                    /** @description The version that measured it. */
                    version: number;
                    /** @description What its routine found, as it said. */
                    report: unknown;
                };
            } | null;
        }[];
        calibration_steps_value: {
            /** @description The part it measures: `dark`, `flat`, `pixel_size` or `colour`. */
            part: string;
            /** @description The action that measures it. */
            action: string;
            /** @description What to load and do first. */
            first: string;
            /** @description Whether the fitted objective's current set has it. */
            done: boolean;
            /**
             * @description The flat's: whether its first place is taken, and its second is next, the slide moved
             *     by hand since (P5.04a).
             * @default false
             */
            second_place: boolean;
        }[];
        pipeline_catalogue_value: {
            /** @description Its stable id, such as `tetera.crop`. */
            id: string;
            /** @description Its version: a recipe may ask for one. */
            version: number;
            /** @description What it does, in a sentence. */
            summary: string;
            /** @description Its inputs, in the order its step takes them. */
            inputs: {
                /** @description Its name, unique among the node's inputs, or among its outputs. */
                name: string;
                /** @description Its type. */
                type: {
                    /** @constant */
                    kind: "raw";
                } | {
                    /** @constant */
                    kind: "image";
                    /** @description Its channels a pixel: 1 or 3. */
                    channels?: number | null;
                    /** @description Its samples' type. */
                    sample?: ("u8" | "u16" | "f32") | null;
                } | {
                    /** @constant */
                    kind: "encoded";
                    /** @description The format. */
                    format: "jpeg";
                } | {
                    /** @constant */
                    kind: "scalar";
                } | {
                    /** @constant */
                    kind: "table";
                };
                /** @description On an output, the input whose type fills in what its own leaves open. */
                follows?: string | null;
                /** @description What it is for, in a sentence. */
                summary: string;
            }[];
            /** @description Its outputs, in the order its step gives them. */
            outputs: {
                /** @description Its name, unique among the node's inputs, or among its outputs. */
                name: string;
                /** @description Its type. */
                type: {
                    /** @constant */
                    kind: "raw";
                } | {
                    /** @constant */
                    kind: "image";
                    /** @description Its channels a pixel: 1 or 3. */
                    channels?: number | null;
                    /** @description Its samples' type. */
                    sample?: ("u8" | "u16" | "f32") | null;
                } | {
                    /** @constant */
                    kind: "encoded";
                    /** @description The format. */
                    format: "jpeg";
                } | {
                    /** @constant */
                    kind: "scalar";
                } | {
                    /** @constant */
                    kind: "table";
                };
                /** @description On an output, the input whose type fills in what its own leaves open. */
                follows?: string | null;
                /** @description What it is for, in a sentence. */
                summary: string;
            }[];
            /** @description Its parameters' JSON Schema. */
            parameters: unknown;
            /** @description The backends it runs on. */
            backends: {
                /** @description The CPU. */
                cpu: boolean;
                /** @description CUDA. */
                cuda: boolean;
            };
            /** @description Whether the fusion pass may fold it into a fused kernel. */
            fusable: boolean;
            /**
             * @description Whether its step keeps state from one run to the next, so it runs every time even on
             *     held inputs.
             */
            stateful: boolean;
            /** @description The extension that gives it, and its version; none for a stock node (P2.03a). */
            extension?: {
                /** @description The extension's id. */
                id: string;
                /** @description Its version. */
                version: string;
            } | null;
            /** @description Why a recipe can't use it here, such as a node on the GPU alone without one. */
            unavailable?: string | null;
        }[];
        pipeline_check_input: {
            /** @description A recipe, as its JSON reads. */
            recipe: {
                /** @description Its name. */
                name: string;
                /** @description What it does. */
                summary?: string;
                /**
                 * @description What it takes, by name, each of a type with nothing left open.
                 * @default {}
                 */
                inputs: {
                    [key: string]: {
                        /** @constant */
                        kind: "raw";
                    } | {
                        /** @constant */
                        kind: "image";
                        /** @description Its channels a pixel: 1 or 3. */
                        channels?: number | null;
                        /** @description Its samples' type. */
                        sample?: ("u8" | "u16" | "f32") | null;
                    } | {
                        /** @constant */
                        kind: "encoded";
                        /** @description The format. */
                        format: "jpeg";
                    } | {
                        /** @constant */
                        kind: "scalar";
                    } | {
                        /** @constant */
                        kind: "table";
                    };
                };
                /** @description Its nodes, in any order. */
                nodes: {
                    /** @description Its id in the recipe, which references to its outputs use. */
                    id: string;
                    /** @description The registry's id for the node, such as `tetera.crop`. */
                    node: string;
                    /** @description The node's version; the latest when left out. */
                    version?: number | null;
                    /**
                     * @description Its parameters, as its schema says.
                     * @default {}
                     */
                    params: unknown;
                    /**
                     * @description What feeds each of its inputs: a recipe input's name, or another node's `node.port`.
                     * @default {}
                     */
                    inputs: {
                        [key: string]: string;
                    };
                }[];
                /** @description What it gives, by name, each from a node's output: `node.port`. */
                outputs: {
                    [key: string]: string;
                };
            };
        };
        pipeline_check_output: {
            /** @description Where in the recipe, such as ``node `stats`, input `image` ``. */
            at: string;
            /** @description What is wrong there. */
            message: string;
            /** @description Where it is, by structure, for a page to show it there. */
            place: {
                /** @constant */
                kind: "recipe";
            } | {
                /** @constant */
                kind: "input";
                /** @description Its name. */
                name: string;
            } | {
                /** @constant */
                kind: "output";
                /** @description Its name. */
                name: string;
            } | {
                /** @constant */
                kind: "node";
                /** @description Its id in the recipe. */
                node: string;
            } | {
                /** @constant */
                kind: "port";
                /** @description The node's id in the recipe. */
                node: string;
                /** @description The input's name. */
                port: string;
            } | {
                /** @constant */
                kind: "parameters";
                /** @description The node's id in the recipe. */
                node: string;
                /**
                 * @description Where in them, a JSON Pointer (RFC 6901), the empty one for the whole; none when the
                 *     node doesn't say, as an extension's may not.
                 */
                pointer?: string | null;
            };
        }[];
        pipeline_check_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["pipeline_check_input"];
            output?: components["schemas"]["pipeline_check_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        pipeline_delete_recipe_input: {
            name: string;
        };
        pipeline_delete_recipe_output: null;
        pipeline_delete_recipe_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["pipeline_delete_recipe_input"];
            output?: components["schemas"]["pipeline_delete_recipe_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        pipeline_get_recipe_input: {
            name: string;
        };
        /** @description A recipe, as its JSON reads. */
        pipeline_get_recipe_output: {
            /** @description Its name. */
            name: string;
            /** @description What it does. */
            summary?: string;
            /**
             * @description What it takes, by name, each of a type with nothing left open.
             * @default {}
             */
            inputs: {
                [key: string]: {
                    /** @constant */
                    kind: "raw";
                } | {
                    /** @constant */
                    kind: "image";
                    /** @description Its channels a pixel: 1 or 3. */
                    channels?: number | null;
                    /** @description Its samples' type. */
                    sample?: ("u8" | "u16" | "f32") | null;
                } | {
                    /** @constant */
                    kind: "encoded";
                    /** @description The format. */
                    format: "jpeg";
                } | {
                    /** @constant */
                    kind: "scalar";
                } | {
                    /** @constant */
                    kind: "table";
                };
            };
            /** @description Its nodes, in any order. */
            nodes: {
                /** @description Its id in the recipe, which references to its outputs use. */
                id: string;
                /** @description The registry's id for the node, such as `tetera.crop`. */
                node: string;
                /** @description The node's version; the latest when left out. */
                version?: number | null;
                /**
                 * @description Its parameters, as its schema says.
                 * @default {}
                 */
                params: unknown;
                /**
                 * @description What feeds each of its inputs: a recipe input's name, or another node's `node.port`.
                 * @default {}
                 */
                inputs: {
                    [key: string]: string;
                };
            }[];
            /** @description What it gives, by name, each from a node's output: `node.port`. */
            outputs: {
                [key: string]: string;
            };
        };
        pipeline_get_recipe_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["pipeline_get_recipe_input"];
            output?: components["schemas"]["pipeline_get_recipe_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        pipeline_recipes_value: {
            /** @description Its name. */
            name: string;
            /** @description What it does. */
            summary: string;
            /** @description Whether it is one of Tetera's own, read only. */
            stock: boolean;
            /** @description When it was first saved; none for a stock one. */
            created?: string | null;
            /** @description When it was last changed; none for a stock one. */
            changed?: string | null;
        }[];
        pipeline_results_input: {
            dataset: string;
        };
        pipeline_results_output: {
            /** @description The recipe's output it holds. */
            output: string;
            /** @description It, as the index has it. */
            dataset: {
                /** @description Its id. */
                id: string;
                /** @description Its project's name. */
                project: string;
                /** @description Its name. */
                name: string;
                /** @description What made it. */
                kind: string;
                /**
                 * Format: date-time
                 * @description When it was made.
                 */
                created: string;
                /** @description Its frames. */
                frames: number;
                /** @description The bytes its files take. */
                bytes: number;
                /** @description Its folder, in the data root. */
                path: string;
                /** @description Whether it is complete: else it is being written. */
                complete: boolean;
                /** @description For a result, the dataset it was derived from. */
                source?: string | null;
            };
            /** @description What it came from. */
            provenance: {
                /** @description The recipe as it ran: each node's version given, its parameters as they were. */
                recipe: {
                    /** @description Its name. */
                    name: string;
                    /** @description What it does. */
                    summary?: string;
                    /**
                     * @description What it takes, by name, each of a type with nothing left open.
                     * @default {}
                     */
                    inputs: {
                        [key: string]: {
                            /** @constant */
                            kind: "raw";
                        } | {
                            /** @constant */
                            kind: "image";
                            /** @description Its channels a pixel: 1 or 3. */
                            channels?: number | null;
                            /** @description Its samples' type. */
                            sample?: ("u8" | "u16" | "f32") | null;
                        } | {
                            /** @constant */
                            kind: "encoded";
                            /** @description The format. */
                            format: "jpeg";
                        } | {
                            /** @constant */
                            kind: "scalar";
                        } | {
                            /** @constant */
                            kind: "table";
                        };
                    };
                    /** @description Its nodes, in any order. */
                    nodes: {
                        /** @description Its id in the recipe, which references to its outputs use. */
                        id: string;
                        /** @description The registry's id for the node, such as `tetera.crop`. */
                        node: string;
                        /** @description The node's version; the latest when left out. */
                        version?: number | null;
                        /**
                         * @description Its parameters, as its schema says.
                         * @default {}
                         */
                        params: unknown;
                        /**
                         * @description What feeds each of its inputs: a recipe input's name, or another node's `node.port`.
                         * @default {}
                         */
                        inputs: {
                            [key: string]: string;
                        };
                    }[];
                    /** @description What it gives, by name, each from a node's output: `node.port`. */
                    outputs: {
                        [key: string]: string;
                    };
                };
                /** @description Each of its nodes, and the version that ran. */
                nodes: {
                    /** @description Its id in the recipe. */
                    id: string;
                    /** @description The registry's id for it, such as `tetera.bilateral`. */
                    node: string;
                    /** @description The version that ran. */
                    version: number;
                }[];
                /** @description What it ran on, as the run names it. */
                inputs: unknown;
                /** @description Tetera's version. */
                tetera: string;
                /** @description The backend it ran on: `cuda` or `cpu`. */
                backend: string;
                /** @description The tiles' size, columns and rows, when it ran in tiles. */
                tiles?: number[] | null;
                /**
                 * @description Its key: SHA-256 over the canonical JSON of the recipe as it ran and its inputs, in
                 *     hexadecimal.
                 */
                key: string;
            };
        }[];
        pipeline_results_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["pipeline_results_input"];
            output?: components["schemas"]["pipeline_results_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        pipeline_run_input: {
            dataset: string;
            recipe: string;
            frames?: string | null;
            tile?: number[] | null;
            whole?: boolean | null;
            colour?: ("calibration" | "recipe") | null;
        };
        /** @description A job. */
        pipeline_run_output: {
            /** @description Its id: a UUID v7, so ids sort by when their jobs were made. */
            id: string;
            /** @description Which runs it. */
            kind: "hardware" | "compute";
            /** @description What it does, such as `capture` or `autofocus`. */
            name: string;
            /** @description Where it stands. */
            state: "queued" | "running" | "succeeded" | "failed" | "cancelled";
            /** @description How far it has got, 0 to 1. */
            progress: number;
            /** @description What it is doing, or did last. */
            message: string;
            /** @description Its log, the latest lines. */
            log: {
                /**
                 * Format: date-time
                 * @description When it was written.
                 */
                time: string;
                /** @description What it says. */
                text: string;
            }[];
            /** @description Its result, once it has succeeded. */
            result?: unknown;
            /** @description Why it failed. */
            error?: string | null;
            /** @description Whether it has been asked to stop. */
            cancel_requested: boolean;
            /** @description The VRAM it asked for, bytes: compute jobs only. */
            vram: number;
            /**
             * Format: date-time
             * @description When it was submitted.
             */
            created: string;
            /** @description When it started. */
            started?: string | null;
            /** @description When it ended. */
            finished?: string | null;
        };
        pipeline_run_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["pipeline_run_input"];
            output?: components["schemas"]["pipeline_run_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        pipeline_save_recipe_input: {
            /** @description A recipe, as its JSON reads. */
            recipe: {
                /** @description Its name. */
                name: string;
                /** @description What it does. */
                summary?: string;
                /**
                 * @description What it takes, by name, each of a type with nothing left open.
                 * @default {}
                 */
                inputs: {
                    [key: string]: {
                        /** @constant */
                        kind: "raw";
                    } | {
                        /** @constant */
                        kind: "image";
                        /** @description Its channels a pixel: 1 or 3. */
                        channels?: number | null;
                        /** @description Its samples' type. */
                        sample?: ("u8" | "u16" | "f32") | null;
                    } | {
                        /** @constant */
                        kind: "encoded";
                        /** @description The format. */
                        format: "jpeg";
                    } | {
                        /** @constant */
                        kind: "scalar";
                    } | {
                        /** @constant */
                        kind: "table";
                    };
                };
                /** @description Its nodes, in any order. */
                nodes: {
                    /** @description Its id in the recipe, which references to its outputs use. */
                    id: string;
                    /** @description The registry's id for the node, such as `tetera.crop`. */
                    node: string;
                    /** @description The node's version; the latest when left out. */
                    version?: number | null;
                    /**
                     * @description Its parameters, as its schema says.
                     * @default {}
                     */
                    params: unknown;
                    /**
                     * @description What feeds each of its inputs: a recipe input's name, or another node's `node.port`.
                     * @default {}
                     */
                    inputs: {
                        [key: string]: string;
                    };
                }[];
                /** @description What it gives, by name, each from a node's output: `node.port`. */
                outputs: {
                    [key: string]: string;
                };
            };
        };
        /** @description A recipe, as the Thing lists it. */
        pipeline_save_recipe_output: {
            /** @description Its name. */
            name: string;
            /** @description What it does. */
            summary: string;
            /** @description Whether it is one of Tetera's own, read only. */
            stock: boolean;
            /** @description When it was first saved; none for a stock one. */
            created?: string | null;
            /** @description When it was last changed; none for a stock one. */
            changed?: string | null;
        };
        pipeline_save_recipe_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["pipeline_save_recipe_input"];
            output?: components["schemas"]["pipeline_save_recipe_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        /** @description The instrument's health: each subsystem's, and the worst of them. */
        status_changed_data: {
            /** @description The roll-up: the worst subsystem's level. */
            level: "ok" | "degraded" | "fault";
            /** @description Each subsystem's health. */
            subsystems: {
                /** @description Its name: `camera`, `stage`, `gpu`, `disks`, `jobs`, `wsl` or `extensions`. */
                name: string;
                /** @description Its level: the worst of its reasons'. */
                level: "ok" | "degraded" | "fault";
                /** @description Why it is at its level, or what it is doing when OK. */
                reasons: string[];
            }[];
            /**
             * Format: date-time
             * @description When it was read.
             */
            at: string;
        };
        /** @description The instrument's health: each subsystem's, and the worst of them. */
        status_status_value: {
            /** @description The roll-up: the worst subsystem's level. */
            level: "ok" | "degraded" | "fault";
            /** @description Each subsystem's health. */
            subsystems: {
                /** @description Its name: `camera`, `stage`, `gpu`, `disks`, `jobs`, `wsl` or `extensions`. */
                name: string;
                /** @description Its level: the worst of its reasons'. */
                level: "ok" | "degraded" | "fault";
                /** @description Why it is at its level, or what it is doing when OK. */
                reasons: string[];
            }[];
            /**
             * Format: date-time
             * @description When it was read.
             */
            at: string;
        };
        logs_files_value: {
            /** @description Its name: the current file's, or a rotated one's, `.1` the newest. */
            name: string;
            /** @description The bytes it holds. */
            bytes: number;
            /**
             * Format: date-time
             * @description When it was last written.
             */
            modified: string;
        }[];
        logs_filter_value: string;
        /** @description A record in the ring, with its sequence number. */
        logs_record_data: {
            /** @description Its place in the order of records: 1 for the first, one more for each after. */
            seq: number;
            /** @description The record. */
            record: {
                /**
                 * Format: date-time
                 * @description When it was recorded.
                 */
                time: string;
                /** @description How severe it is. */
                level: "trace" | "debug" | "info" | "warn" | "error" | "critical";
                /** @description Where it came from: a module path, such as `tetera_sim::camera`. */
                target: string;
                /** @description What it says. */
                message: string;
                /** @description Its other fields, by name, as text. */
                fields?: {
                    [key: string]: string;
                };
            };
        };
        /** @description The ring as it stands. */
        logs_ring_value: {
            /** @description The records it holds at most. */
            capacity: number;
            /** @description The records it holds. */
            held: number;
            /** @description The records pushed out of it, the oldest, to make room. */
            dropped: number;
            /** @description The newest record's number, 0 before the first. */
            last_seq: number;
        };
        logs_search_input: {
            level?: ("trace" | "debug" | "info" | "warn" | "error" | "critical") | null;
            target?: string | null;
            since?: string | null;
            until?: string | null;
            text?: string | null;
            limit?: number | null;
            after_seq?: number | null;
        };
        logs_search_output: {
            /** @description Its place in the order of records: 1 for the first, one more for each after. */
            seq: number;
            /** @description The record. */
            record: {
                /**
                 * Format: date-time
                 * @description When it was recorded.
                 */
                time: string;
                /** @description How severe it is. */
                level: "trace" | "debug" | "info" | "warn" | "error" | "critical";
                /** @description Where it came from: a module path, such as `tetera_sim::camera`. */
                target: string;
                /** @description What it says. */
                message: string;
                /** @description Its other fields, by name, as text. */
                fields?: {
                    [key: string]: string;
                };
            };
        }[];
        logs_search_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["logs_search_input"];
            output?: components["schemas"]["logs_search_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        /** @description The settings, and what they make of the server. */
        settings_changed_data: {
            /** @description The settings as kept. */
            settings: {
                /**
                 * @description Where Tetera keeps its files.
                 * @default {
                 *       "root": null,
                 *       "scratch": null
                 *     }
                 */
                data: {
                    /** @description The data root, over the configuration's, from the next start. */
                    root?: string | null;
                    /** @description The scratch root, over the configuration's, from the next start. */
                    scratch?: string | null;
                };
                /**
                 * @description Logging.
                 * @default {
                 *       "filter": null
                 *     }
                 */
                log: {
                    /** @description The filter, over the configuration's, as `RUST_LOG` takes it. */
                    filter?: string | null;
                };
            };
            /** @description The file they are kept in. */
            file: string;
            /** @description The log filter in force now. */
            log_filter: string;
            /** @description The data root the server runs with now. */
            data_root: string;
            /** @description The scratch root the server runs with now. */
            scratch_root: string;
            /** @description The log filter the configuration gives, which a reset goes back to. */
            log_filter_configured: string;
            /**
             * @description Every change that waits for the next start, and why: a root changed since this start,
             *     and each extension whose next start differs from this one's. Empty, none does.
             */
            restart_needed: {
                /** @description What waits. */
                what: "data_root" | "scratch_root" | "extension";
                /** @description The extension's id, for an extension's change. */
                extension?: string | null;
                /** @description Why, in words. */
                why: string;
            }[];
        };
        settings_set_log_filter_input: {
            filter?: string | null;
        };
        /** @description The settings, and what they make of the server. */
        settings_set_log_filter_output: {
            /** @description The settings as kept. */
            settings: {
                /**
                 * @description Where Tetera keeps its files.
                 * @default {
                 *       "root": null,
                 *       "scratch": null
                 *     }
                 */
                data: {
                    /** @description The data root, over the configuration's, from the next start. */
                    root?: string | null;
                    /** @description The scratch root, over the configuration's, from the next start. */
                    scratch?: string | null;
                };
                /**
                 * @description Logging.
                 * @default {
                 *       "filter": null
                 *     }
                 */
                log: {
                    /** @description The filter, over the configuration's, as `RUST_LOG` takes it. */
                    filter?: string | null;
                };
            };
            /** @description The file they are kept in. */
            file: string;
            /** @description The log filter in force now. */
            log_filter: string;
            /** @description The data root the server runs with now. */
            data_root: string;
            /** @description The scratch root the server runs with now. */
            scratch_root: string;
            /** @description The log filter the configuration gives, which a reset goes back to. */
            log_filter_configured: string;
            /**
             * @description Every change that waits for the next start, and why: a root changed since this start,
             *     and each extension whose next start differs from this one's. Empty, none does.
             */
            restart_needed: {
                /** @description What waits. */
                what: "data_root" | "scratch_root" | "extension";
                /** @description The extension's id, for an extension's change. */
                extension?: string | null;
                /** @description Why, in words. */
                why: string;
            }[];
        };
        settings_set_log_filter_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["settings_set_log_filter_input"];
            output?: components["schemas"]["settings_set_log_filter_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        /**
         * @description What `set_roots` changes: each root given, a path or `null` for the configuration's; a root
         *     not given is left as it is.
         */
        settings_set_roots_input: {
            /** @description The data root, absolute, or `null` for the configuration's; left out, it is unchanged. */
            data?: string | null;
            /**
             * @description The scratch root, absolute, or `null` for the configuration's; left out, it is
             *     unchanged.
             */
            scratch?: string | null;
        };
        /** @description The settings, and what they make of the server. */
        settings_set_roots_output: {
            /** @description The settings as kept. */
            settings: {
                /**
                 * @description Where Tetera keeps its files.
                 * @default {
                 *       "root": null,
                 *       "scratch": null
                 *     }
                 */
                data: {
                    /** @description The data root, over the configuration's, from the next start. */
                    root?: string | null;
                    /** @description The scratch root, over the configuration's, from the next start. */
                    scratch?: string | null;
                };
                /**
                 * @description Logging.
                 * @default {
                 *       "filter": null
                 *     }
                 */
                log: {
                    /** @description The filter, over the configuration's, as `RUST_LOG` takes it. */
                    filter?: string | null;
                };
            };
            /** @description The file they are kept in. */
            file: string;
            /** @description The log filter in force now. */
            log_filter: string;
            /** @description The data root the server runs with now. */
            data_root: string;
            /** @description The scratch root the server runs with now. */
            scratch_root: string;
            /** @description The log filter the configuration gives, which a reset goes back to. */
            log_filter_configured: string;
            /**
             * @description Every change that waits for the next start, and why: a root changed since this start,
             *     and each extension whose next start differs from this one's. Empty, none does.
             */
            restart_needed: {
                /** @description What waits. */
                what: "data_root" | "scratch_root" | "extension";
                /** @description The extension's id, for an extension's change. */
                extension?: string | null;
                /** @description Why, in words. */
                why: string;
            }[];
        };
        settings_set_roots_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["settings_set_roots_input"];
            output?: components["schemas"]["settings_set_roots_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        /** @description The settings, and what they make of the server. */
        settings_settings_value: {
            /** @description The settings as kept. */
            settings: {
                /**
                 * @description Where Tetera keeps its files.
                 * @default {
                 *       "root": null,
                 *       "scratch": null
                 *     }
                 */
                data: {
                    /** @description The data root, over the configuration's, from the next start. */
                    root?: string | null;
                    /** @description The scratch root, over the configuration's, from the next start. */
                    scratch?: string | null;
                };
                /**
                 * @description Logging.
                 * @default {
                 *       "filter": null
                 *     }
                 */
                log: {
                    /** @description The filter, over the configuration's, as `RUST_LOG` takes it. */
                    filter?: string | null;
                };
            };
            /** @description The file they are kept in. */
            file: string;
            /** @description The log filter in force now. */
            log_filter: string;
            /** @description The data root the server runs with now. */
            data_root: string;
            /** @description The scratch root the server runs with now. */
            scratch_root: string;
            /** @description The log filter the configuration gives, which a reset goes back to. */
            log_filter_configured: string;
            /**
             * @description Every change that waits for the next start, and why: a root changed since this start,
             *     and each extension whose next start differs from this one's. Empty, none does.
             */
            restart_needed: {
                /** @description What waits. */
                what: "data_root" | "scratch_root" | "extension";
                /** @description The extension's id, for an extension's change. */
                extension?: string | null;
                /** @description Why, in words. */
                why: string;
            }[];
        };
        /** @description The actions, and whether the server makes every one a dry run. */
        power_actions_value: {
            /** @description Every request a dry run. */
            dry_run: boolean;
            /** @description How long a request waits for its confirmation, s. */
            confirm_within_s: number;
            /** @description Each action. */
            actions: {
                /** @description The action. */
                action: "restart_service" | "restart_wsl" | "reboot" | "shutdown";
                /** @description What it does. */
                what: string;
                /** @description The commands it runs. */
                commands: string[];
            }[];
        };
        power_confirm_input: {
            token: string;
        };
        /** @description A confirmed request's end. */
        power_confirm_output: {
            /** @description The action. */
            action: "restart_service" | "restart_wsl" | "reboot" | "shutdown";
            /** @description Whether it was a dry run, which ran nothing. */
            dry_run: boolean;
            /** @description The commands it ran, or would have. */
            commands: string[];
            /** @description Each command's output, none for a dry run. */
            output: string[];
        };
        power_confirm_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["power_confirm_input"];
            output?: components["schemas"]["power_confirm_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        power_request_input: {
            /** @description A power action. */
            action: "restart_service" | "restart_wsl" | "reboot" | "shutdown";
            /** @default false */
            dry_run: boolean;
            /** @default false */
            force: boolean;
        };
        /** @description A request, waiting for its confirmation. */
        power_request_output: {
            /** @description What confirms it, once. */
            token: string;
            /** @description The action. */
            action: "restart_service" | "restart_wsl" | "reboot" | "shutdown";
            /** @description Whether it is a dry run. */
            dry_run: boolean;
            /** @description The commands it would run. */
            commands: string[];
            /**
             * Format: date-time
             * @description When it expires, unconfirmed.
             */
            expires: string;
        };
        power_request_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["power_request_input"];
            output?: components["schemas"]["power_request_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        extensions_act_input: {
            extension: string;
            panel: string;
            action: string;
            values?: {
                [key: string]: unknown;
            } | null;
            dataset?: string | null;
        };
        /** @description A job. */
        extensions_act_output: {
            /** @description Its id: a UUID v7, so ids sort by when their jobs were made. */
            id: string;
            /** @description Which runs it. */
            kind: "hardware" | "compute";
            /** @description What it does, such as `capture` or `autofocus`. */
            name: string;
            /** @description Where it stands. */
            state: "queued" | "running" | "succeeded" | "failed" | "cancelled";
            /** @description How far it has got, 0 to 1. */
            progress: number;
            /** @description What it is doing, or did last. */
            message: string;
            /** @description Its log, the latest lines. */
            log: {
                /**
                 * Format: date-time
                 * @description When it was written.
                 */
                time: string;
                /** @description What it says. */
                text: string;
            }[];
            /** @description Its result, once it has succeeded. */
            result?: unknown;
            /** @description Why it failed. */
            error?: string | null;
            /** @description Whether it has been asked to stop. */
            cancel_requested: boolean;
            /** @description The VRAM it asked for, bytes: compute jobs only. */
            vram: number;
            /**
             * Format: date-time
             * @description When it was submitted.
             */
            created: string;
            /** @description When it started. */
            started?: string | null;
            /** @description When it ended. */
            finished?: string | null;
        };
        extensions_act_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["extensions_act_input"];
            output?: components["schemas"]["extensions_act_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        extensions_disable_input: {
            id: string;
        };
        /** @description An extension's state. */
        extensions_disable_output: {
            /** @description The version installed. */
            version: string;
            /** @description Its package's SHA-256, in hex. */
            sha256: string;
            /** @description Whether a start loads it. */
            enabled: boolean;
            /** @description Whether the next start removes it. */
            remove: boolean;
        };
        extensions_disable_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["extensions_disable_input"];
            output?: components["schemas"]["extensions_disable_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        extensions_enable_input: {
            id: string;
        };
        /** @description An extension's state. */
        extensions_enable_output: {
            /** @description The version installed. */
            version: string;
            /** @description Its package's SHA-256, in hex. */
            sha256: string;
            /** @description Whether a start loads it. */
            enabled: boolean;
            /** @description Whether the next start removes it. */
            remove: boolean;
        };
        extensions_enable_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["extensions_enable_input"];
            output?: components["schemas"]["extensions_enable_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        extensions_installed_value: {
            /** @description Its id. */
            id: string;
            /**
             * @description Its state: the version installed, its package's SHA-256, enabled or not, removal
             *     asked or not. None if it can't be read.
             */
            state?: {
                /** @description The version installed. */
                version: string;
                /** @description Its package's SHA-256, in hex. */
                sha256: string;
                /** @description Whether a start loads it. */
                enabled: boolean;
                /** @description Whether the next start removes it. */
                remove: boolean;
            } | null;
            /** @description What its manifest says, if it can be read. */
            about?: {
                /** @description Its name, for people. */
                name: string;
                /** @description Who publishes it. */
                publisher: string;
                /** @description Its licence, an SPDX expression. */
                license: string;
                /** @description What it does. */
                description: string;
                /** @description The extension API versions it works with. */
                extension_api: string;
                /** @description `rust` or `python`. */
                kind: string;
                /** @description The nodes it gives. */
                nodes: string[];
                /** @description The workflows it gives. */
                workflows: string[];
                /** @description The panels it gives. */
                panels: string[];
                /** @description What it asks the host to lend it: `gpu`, `instrument`. */
                permissions: string[];
            } | null;
            /** @description What the next start will do with it. */
            next: {
                /** @description Its version, empty if its state can't be read. */
                version: string;
                /** @description What the start does with it. */
                does: "load" | "disabled" | "removed" | "failed";
                /** @description Why it fails, if it does. */
                why?: string | null;
            };
        }[];
        extensions_panels_value: {
            /** @description The extension it is from. */
            extension: {
                /** @description Its ID. */
                id: string;
                /** @description Its version. */
                version: string;
            };
            /** @description Its id. */
            id: string;
            /** @description What is above it. */
            title: string;
            /** @description What it is for. */
            summary: string;
            /** @description The tab it goes in. */
            tab: "live" | "scan" | "gallery" | "workspace";
            /** @description Its picture's path on the server, if it has one. */
            icon?: string | null;
            /** @description Its form, as a JSON Schema: an object, its fields in the order they are shown. */
            form: unknown;
            /** @description Its buttons. */
            actions: {
                /** @description Its id, the panel's own. */
                id: string;
                /** @description What is on it. */
                label: string;
                /** @description What it does. */
                summary: string;
                /** @description The node it runs on the frame in view, if it runs one. */
                node?: string | null;
                /** @description The workflow it runs, if it runs one. */
                workflow?: string | null;
            }[];
            /** @description What it shows of what its actions make. */
            results: {
                /** @description What is above it. */
                title: string;
                /** @description The kind of artifact it shows. */
                kind: "image" | "pyramid" | "volume" | "table" | "annotations" | "report";
                /** @description The artifact's name; none for each of that kind. */
                artifact?: string | null;
            }[];
        }[];
        extensions_pending_value: {
            /** @description Its id. */
            id: string;
            /** @description What this start did, or none if it wasn't installed. */
            now?: {
                /** @description Its version, empty if its state can't be read. */
                version: string;
                /** @description What the start does with it. */
                does: "load" | "disabled" | "removed" | "failed";
                /** @description Why it fails, if it does. */
                why?: string | null;
            } | null;
            /** @description What the next start will do, or none if it will be gone. */
            next?: {
                /** @description Its version, empty if its state can't be read. */
                version: string;
                /** @description What the start does with it. */
                does: "load" | "disabled" | "removed" | "failed";
                /** @description Why it fails, if it does. */
                why?: string | null;
            } | null;
        }[];
        extensions_plan_value: {
            /** @description Its id. */
            id: string;
            /** @description Its version, empty if its state can't be read. */
            version: string;
            /** @description What the start does with it. */
            does: "load" | "disabled" | "removed" | "failed";
            /** @description Why it fails, if it does. */
            why?: string | null;
        }[];
        extensions_remove_input: {
            id: string;
        };
        /** @description An extension's state. */
        extensions_remove_output: {
            /** @description The version installed. */
            version: string;
            /** @description Its package's SHA-256, in hex. */
            sha256: string;
            /** @description Whether a start loads it. */
            enabled: boolean;
            /** @description Whether the next start removes it. */
            remove: boolean;
        };
        extensions_remove_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["extensions_remove_input"];
            output?: components["schemas"]["extensions_remove_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        workflows_catalogue_value: {
            /** @description Its ID. */
            id: string;
            /** @description What it does. */
            summary: string;
            /** @description Its parameters' JSON Schema. */
            parameters: unknown;
            /** @description The extension it is from. */
            extension: {
                /** @description Its ID. */
                id: string;
                /** @description Its version. */
                version: string;
            };
        }[];
        workflows_run_input: {
            workflow: string;
            parameters?: unknown;
        };
        /** @description A job. */
        workflows_run_output: {
            /** @description Its id: a UUID v7, so ids sort by when their jobs were made. */
            id: string;
            /** @description Which runs it. */
            kind: "hardware" | "compute";
            /** @description What it does, such as `capture` or `autofocus`. */
            name: string;
            /** @description Where it stands. */
            state: "queued" | "running" | "succeeded" | "failed" | "cancelled";
            /** @description How far it has got, 0 to 1. */
            progress: number;
            /** @description What it is doing, or did last. */
            message: string;
            /** @description Its log, the latest lines. */
            log: {
                /**
                 * Format: date-time
                 * @description When it was written.
                 */
                time: string;
                /** @description What it says. */
                text: string;
            }[];
            /** @description Its result, once it has succeeded. */
            result?: unknown;
            /** @description Why it failed. */
            error?: string | null;
            /** @description Whether it has been asked to stop. */
            cancel_requested: boolean;
            /** @description The VRAM it asked for, bytes: compute jobs only. */
            vram: number;
            /**
             * Format: date-time
             * @description When it was submitted.
             */
            created: string;
            /** @description When it started. */
            started?: string | null;
            /** @description When it ended. */
            finished?: string | null;
        };
        workflows_run_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["workflows_run_input"];
            output?: components["schemas"]["workflows_run_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        workspace_annotations_input: {
            dataset: string;
        };
        workspace_annotations_output: {
            /** @description The frame, from 0. */
            frame: number;
            /** @description The artifact that keeps them. */
            artifact: string;
            /**
             * Format: date-time
             * @description When they were saved.
             */
            saved: string;
            /** @description The shapes. */
            shapes: {
                /** @description Where it is. */
                at: {
                    /** @constant */
                    shape: "point";
                    /** @description Its x. */
                    x: number;
                    /** @description Its y. */
                    y: number;
                } | {
                    /** @constant */
                    shape: "line";
                    /** @description Its points, each an x and a y. */
                    points: number[][];
                } | {
                    /** @constant */
                    shape: "polygon";
                    /** @description Its points, each an x and a y. */
                    points: number[][];
                } | {
                    /** @constant */
                    shape: "box";
                    /** @description Its left side. */
                    x: number;
                    /** @description Its top. */
                    y: number;
                    /** @description Its width. */
                    width: number;
                    /** @description Its height. */
                    height: number;
                };
                /** @description What it is of. */
                label?: string;
                /** @description What else is known of it: numbers, text, true or false. */
                properties?: {
                    [key: string]: unknown;
                };
            }[];
        }[];
        workspace_annotations_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["workspace_annotations_input"];
            output?: components["schemas"]["workspace_annotations_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        /** @description A frame whose annotations changed. */
        workspace_changed_data: {
            /** @description The dataset. */
            dataset: string;
            /** @description The frame, from 0. */
            frame: number;
        };
        workspace_delete_annotations_input: {
            dataset: string;
            frame: number;
        };
        workspace_delete_annotations_output: boolean;
        workspace_delete_annotations_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["workspace_delete_annotations_input"];
            output?: components["schemas"]["workspace_delete_annotations_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        workspace_measure_input: {
            dataset: string;
            frame: number;
            shapes: {
                /** @description Where it is. */
                at: {
                    /** @constant */
                    shape: "point";
                    /** @description Its x. */
                    x: number;
                    /** @description Its y. */
                    y: number;
                } | {
                    /** @constant */
                    shape: "line";
                    /** @description Its points, each an x and a y. */
                    points: number[][];
                } | {
                    /** @constant */
                    shape: "polygon";
                    /** @description Its points, each an x and a y. */
                    points: number[][];
                } | {
                    /** @constant */
                    shape: "box";
                    /** @description Its left side. */
                    x: number;
                    /** @description Its top. */
                    y: number;
                    /** @description Its width. */
                    width: number;
                    /** @description Its height. */
                    height: number;
                };
                /** @description What it is of. */
                label?: string;
                /** @description What else is known of it: numbers, text, true or false. */
                properties?: {
                    [key: string]: unknown;
                };
            }[];
            table?: string | null;
        };
        workspace_measure_output: {
            /** @description Its length, pixels: a line's, or a polygon's or a box's perimeter; none for a point. */
            length_px?: number | null;
            /** @description Its length, µm. */
            length_um?: number | null;
            /** @description Its area, pixels: a polygon's or a box's; none for a point or a line. */
            area_px?: number | null;
            /** @description Its area, µm². */
            area_um2?: number | null;
            /** @description The pixels its intensity is of. */
            pixels: number;
            /** @description Each channel's intensity, none if it covers no pixel of the frame. */
            intensity: {
                /** @description The mean. */
                mean: number;
                /** @description The standard deviation, of the pixels themselves. */
                std: number;
                /** @description The least. */
                min: number;
                /** @description The most. */
                max: number;
            }[];
            /** @description The table's points in it: a polygon's or a box's, when a table is given. */
            count?: number | null;
        }[];
        workspace_measure_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["workspace_measure_input"];
            output?: components["schemas"]["workspace_measure_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        workspace_save_annotations_input: {
            dataset: string;
            frame: number;
            shapes: {
                /** @description Where it is. */
                at: {
                    /** @constant */
                    shape: "point";
                    /** @description Its x. */
                    x: number;
                    /** @description Its y. */
                    y: number;
                } | {
                    /** @constant */
                    shape: "line";
                    /** @description Its points, each an x and a y. */
                    points: number[][];
                } | {
                    /** @constant */
                    shape: "polygon";
                    /** @description Its points, each an x and a y. */
                    points: number[][];
                } | {
                    /** @constant */
                    shape: "box";
                    /** @description Its left side. */
                    x: number;
                    /** @description Its top. */
                    y: number;
                    /** @description Its width. */
                    width: number;
                    /** @description Its height. */
                    height: number;
                };
                /** @description What it is of. */
                label?: string;
                /** @description What else is known of it: numbers, text, true or false. */
                properties?: {
                    [key: string]: unknown;
                };
            }[];
        };
        workspace_save_annotations_output: {
            /** @description The frame, from 0. */
            frame: number;
            /** @description The artifact that keeps them. */
            artifact: string;
            /**
             * Format: date-time
             * @description When they were saved.
             */
            saved: string;
            /** @description The shapes. */
            shapes: {
                /** @description Where it is. */
                at: {
                    /** @constant */
                    shape: "point";
                    /** @description Its x. */
                    x: number;
                    /** @description Its y. */
                    y: number;
                } | {
                    /** @constant */
                    shape: "line";
                    /** @description Its points, each an x and a y. */
                    points: number[][];
                } | {
                    /** @constant */
                    shape: "polygon";
                    /** @description Its points, each an x and a y. */
                    points: number[][];
                } | {
                    /** @constant */
                    shape: "box";
                    /** @description Its left side. */
                    x: number;
                    /** @description Its top. */
                    y: number;
                    /** @description Its width. */
                    width: number;
                    /** @description Its height. */
                    height: number;
                };
                /** @description What it is of. */
                label?: string;
                /** @description What else is known of it: numbers, text, true or false. */
                properties?: {
                    [key: string]: unknown;
                };
            }[];
        } | null;
        workspace_save_annotations_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["workspace_save_annotations_input"];
            output?: components["schemas"]["workspace_save_annotations_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        reports_delete_template_input: {
            name: string;
        };
        reports_delete_template_output: null;
        reports_delete_template_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["reports_delete_template_input"];
            output?: components["schemas"]["reports_delete_template_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        reports_get_template_input: {
            name: string;
        };
        /** @description A report's template. */
        reports_get_template_output: {
            /** @description Its name. */
            name: string;
            /**
             * @description What it makes, in a sentence.
             * @default
             */
            summary: string;
            /** @description The report's title, filled from the dataset. */
            title: string;
            /** @description Its blocks, their artifacts by name. */
            blocks: ({
                /** @constant */
                kind: "heading";
                /** @description Its text. */
                text: string;
                /**
                 * @description Its level, from 2 to 6.
                 * @default 2
                 */
                level: number;
            } | {
                /** @constant */
                kind: "text";
                /** @description The text, in Markdown's subset. */
                markdown: string;
            } | {
                /** @constant */
                kind: "table";
                /** @description The artifact: its id in a report, its name in a template. */
                artifact: string;
                /** @description Its caption: the artifact's name if not given. */
                caption?: string | null;
            } | {
                /** @constant */
                kind: "frame";
                /** @description The frame, from 0. */
                frame: number;
                /** @description The region of it shown: the whole frame if not given. */
                region?: {
                    /** @description Its left side. */
                    x: number;
                    /** @description Its top. */
                    y: number;
                    /** @description Its width, 1 at least. */
                    width: number;
                    /** @description Its height, 1 at least. */
                    height: number;
                } | null;
                /**
                 * @description Its look: each left out as the viewer has it.
                 * @default {
                 *       "black": null,
                 *       "white": null,
                 *       "gamma": null
                 *     }
                 */
                look: {
                    /** @description The value shown as black. */
                    black?: number | null;
                    /** @description The value shown as white. */
                    white?: number | null;
                    /** @description The tone curve's γ, above 0: 1 is linear. */
                    gamma?: number | null;
                };
                /** @description Its caption: the frame, and its region, if not given. */
                caption?: string | null;
            } | {
                /** @constant */
                kind: "image";
                /** @description The artifact: its id in a report, its name in a template. */
                artifact: string;
                /**
                 * @description Its look.
                 * @default {
                 *       "black": null,
                 *       "white": null,
                 *       "gamma": null
                 *     }
                 */
                look: {
                    /** @description The value shown as black. */
                    black?: number | null;
                    /** @description The value shown as white. */
                    white?: number | null;
                    /** @description The tone curve's γ, above 0: 1 is linear. */
                    gamma?: number | null;
                };
                /** @description Its caption: the artifact's name if not given. */
                caption?: string | null;
            } | {
                /** @constant */
                kind: "annotations";
                /** @description The artifact: its id in a report, its name in a template. */
                artifact: string;
                /**
                 * @description The frame's look.
                 * @default {
                 *       "black": null,
                 *       "white": null,
                 *       "gamma": null
                 *     }
                 */
                look: {
                    /** @description The value shown as black. */
                    black?: number | null;
                    /** @description The value shown as white. */
                    white?: number | null;
                    /** @description The tone curve's γ, above 0: 1 is linear. */
                    gamma?: number | null;
                };
                /** @description Its caption: the artifact's name and its frame if not given. */
                caption?: string | null;
            } | {
                /** @constant */
                kind: "measurements";
                /** @description The frame, from 0. */
                frame: number;
                /** @description Its caption: the frame's if not given. */
                caption?: string | null;
            } | {
                /** @constant */
                kind: "chart";
                /** @description The table: its id in a report, its name in a template. */
                artifact: string;
                /** @description The column's name. */
                column: string;
                /** @description What it shows of it. */
                chart: "histogram" | "series";
                /** @description A histogram's bins, 1 to 100: by Sturges' rule if not given. */
                bins?: number | null;
                /** @description Its caption: the table's name and the column's if not given. */
                caption?: string | null;
            } | {
                /** @constant */
                kind: "report";
                /** @description The artifact: its id in a report, its name in a template. */
                artifact: string;
            })[];
        };
        reports_get_template_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["reports_get_template_input"];
            output?: components["schemas"]["reports_get_template_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        reports_make_input: {
            template: string;
            dataset: string;
        };
        /** @description A job. */
        reports_make_output: {
            /** @description Its id: a UUID v7, so ids sort by when their jobs were made. */
            id: string;
            /** @description Which runs it. */
            kind: "hardware" | "compute";
            /** @description What it does, such as `capture` or `autofocus`. */
            name: string;
            /** @description Where it stands. */
            state: "queued" | "running" | "succeeded" | "failed" | "cancelled";
            /** @description How far it has got, 0 to 1. */
            progress: number;
            /** @description What it is doing, or did last. */
            message: string;
            /** @description Its log, the latest lines. */
            log: {
                /**
                 * Format: date-time
                 * @description When it was written.
                 */
                time: string;
                /** @description What it says. */
                text: string;
            }[];
            /** @description Its result, once it has succeeded. */
            result?: unknown;
            /** @description Why it failed. */
            error?: string | null;
            /** @description Whether it has been asked to stop. */
            cancel_requested: boolean;
            /** @description The VRAM it asked for, bytes: compute jobs only. */
            vram: number;
            /**
             * Format: date-time
             * @description When it was submitted.
             */
            created: string;
            /** @description When it started. */
            started?: string | null;
            /** @description When it ended. */
            finished?: string | null;
        };
        reports_make_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["reports_make_input"];
            output?: components["schemas"]["reports_make_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        reports_save_template_input: {
            /** @description A report's template. */
            template: {
                /** @description Its name. */
                name: string;
                /**
                 * @description What it makes, in a sentence.
                 * @default
                 */
                summary: string;
                /** @description The report's title, filled from the dataset. */
                title: string;
                /** @description Its blocks, their artifacts by name. */
                blocks: ({
                    /** @constant */
                    kind: "heading";
                    /** @description Its text. */
                    text: string;
                    /**
                     * @description Its level, from 2 to 6.
                     * @default 2
                     */
                    level: number;
                } | {
                    /** @constant */
                    kind: "text";
                    /** @description The text, in Markdown's subset. */
                    markdown: string;
                } | {
                    /** @constant */
                    kind: "table";
                    /** @description The artifact: its id in a report, its name in a template. */
                    artifact: string;
                    /** @description Its caption: the artifact's name if not given. */
                    caption?: string | null;
                } | {
                    /** @constant */
                    kind: "frame";
                    /** @description The frame, from 0. */
                    frame: number;
                    /** @description The region of it shown: the whole frame if not given. */
                    region?: {
                        /** @description Its left side. */
                        x: number;
                        /** @description Its top. */
                        y: number;
                        /** @description Its width, 1 at least. */
                        width: number;
                        /** @description Its height, 1 at least. */
                        height: number;
                    } | null;
                    /**
                     * @description Its look: each left out as the viewer has it.
                     * @default {
                     *       "black": null,
                     *       "white": null,
                     *       "gamma": null
                     *     }
                     */
                    look: {
                        /** @description The value shown as black. */
                        black?: number | null;
                        /** @description The value shown as white. */
                        white?: number | null;
                        /** @description The tone curve's γ, above 0: 1 is linear. */
                        gamma?: number | null;
                    };
                    /** @description Its caption: the frame, and its region, if not given. */
                    caption?: string | null;
                } | {
                    /** @constant */
                    kind: "image";
                    /** @description The artifact: its id in a report, its name in a template. */
                    artifact: string;
                    /**
                     * @description Its look.
                     * @default {
                     *       "black": null,
                     *       "white": null,
                     *       "gamma": null
                     *     }
                     */
                    look: {
                        /** @description The value shown as black. */
                        black?: number | null;
                        /** @description The value shown as white. */
                        white?: number | null;
                        /** @description The tone curve's γ, above 0: 1 is linear. */
                        gamma?: number | null;
                    };
                    /** @description Its caption: the artifact's name if not given. */
                    caption?: string | null;
                } | {
                    /** @constant */
                    kind: "annotations";
                    /** @description The artifact: its id in a report, its name in a template. */
                    artifact: string;
                    /**
                     * @description The frame's look.
                     * @default {
                     *       "black": null,
                     *       "white": null,
                     *       "gamma": null
                     *     }
                     */
                    look: {
                        /** @description The value shown as black. */
                        black?: number | null;
                        /** @description The value shown as white. */
                        white?: number | null;
                        /** @description The tone curve's γ, above 0: 1 is linear. */
                        gamma?: number | null;
                    };
                    /** @description Its caption: the artifact's name and its frame if not given. */
                    caption?: string | null;
                } | {
                    /** @constant */
                    kind: "measurements";
                    /** @description The frame, from 0. */
                    frame: number;
                    /** @description Its caption: the frame's if not given. */
                    caption?: string | null;
                } | {
                    /** @constant */
                    kind: "chart";
                    /** @description The table: its id in a report, its name in a template. */
                    artifact: string;
                    /** @description The column's name. */
                    column: string;
                    /** @description What it shows of it. */
                    chart: "histogram" | "series";
                    /** @description A histogram's bins, 1 to 100: by Sturges' rule if not given. */
                    bins?: number | null;
                    /** @description Its caption: the table's name and the column's if not given. */
                    caption?: string | null;
                } | {
                    /** @constant */
                    kind: "report";
                    /** @description The artifact: its id in a report, its name in a template. */
                    artifact: string;
                })[];
            };
        };
        /** @description A template, as the Thing lists it. */
        reports_save_template_output: {
            /** @description Its name. */
            name: string;
            /** @description What it makes. */
            summary: string;
            /** @description Whether it is one of Tetera's own, read only. */
            stock: boolean;
            /** @description When it was first saved; none for a stock one. */
            created?: string | null;
            /** @description When it was last changed; none for a stock one. */
            changed?: string | null;
        };
        reports_save_template_invocation: {
            status: components["schemas"]["InvocationStatus"];
            /** Format: uuid */
            id: string;
            action: string;
            /** Format: uri */
            href: string;
            timeStarted: string | null;
            timeRequested: string | null;
            timeCompleted: string | null;
            links?: components["schemas"]["LinkElement"][];
            input: components["schemas"]["reports_save_template_input"];
            output?: components["schemas"]["reports_save_template_output"] | null;
            log: components["schemas"]["LogRecordModel"][];
            error?: components["schemas"]["ProblemDetails"] | null;
        };
        reports_templates_value: {
            /** @description Its name. */
            name: string;
            /** @description What it makes. */
            summary: string;
            /** @description Whether it is one of Tetera's own, read only. */
            stock: boolean;
            /** @description When it was first saved; none for a stock one. */
            created?: string | null;
            /** @description When it was last changed; none for a stock one. */
            changed?: string | null;
        }[];
    };
    responses: never;
    parameters: never;
    requestBodies: never;
    headers: never;
    pathItems: never;
}
export type $defs = Record<string, never>;
export interface operations {
    list_all_invocations_action_invocations_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    action_invocation_action_invocations__id__get: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Invocation"];
                };
            };
            /** @description Invocation ID not found */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    delete_invocation_action_invocations__id__delete: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Cancel request sent */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": unknown;
                };
            };
            /** @description Invocation ID not found */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
            /** @description Invocation may not be cancelled */
            503: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    action_invocation_output_action_invocations__id__output_get: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Action invocation output */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": unknown;
                    "*/*": unknown;
                };
            };
            /** @description Invocation ID not found */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
            /** @description No result is available for this invocation */
            503: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    download_blob_blob__blob_id__get: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                blob_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "*/*": unknown;
                };
            };
            /** @description Blob not found */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    thing_descriptions_thing_descriptions__get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": {
                        [key: string]: components["schemas"]["ThingDescription"];
                    };
                };
            };
        };
    };
    thing_paths_things__get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": {
                        [key: string]: string;
                    };
                };
            };
        };
    };
    well_known_wot__well_known_wot_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/td+json": components["schemas"]["ThingDescription"];
                };
            };
        };
    };
    directory_things_directory_things_get: {
        parameters: {
            query?: {
                /** @description How many TDs to skip */
                offset?: number;
                /** @description How many TDs in a page (at least 1) */
                limit?: number;
                format?: "array" | "collection";
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/ld+json": components["schemas"]["ThingDescription"][] | Record<string, never>;
                };
            };
            /** @description Invalid query arguments */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    directory_thing_directory_things__id__get: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/td+json": components["schemas"]["ThingDescription"];
                };
            };
            /** @description No TD has this ID */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    get_property_system_build_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of build */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["system_build_value"];
                };
            };
        };
    };
    get_property_system_compute_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of compute */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["system_compute_value"];
                };
            };
        };
    };
    get_property_system_disks_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of disks */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["system_disks_value"];
                };
            };
        };
    };
    get_property_system_memory_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of memory */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["system_memory_value"];
                };
            };
        };
    };
    get_property_system_platform_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of platform */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["system_platform_value"];
                };
            };
        };
    };
    get_property_system_uptime_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of uptime */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["system_uptime_value"];
                };
            };
        };
    };
    get_property_system_version_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of version */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["system_version_value"];
                };
            };
        };
    };
    read_all_properties_system_properties_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": Record<string, never>;
                    "text/event-stream": string;
                };
            };
        };
    };
    things_system_system__get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ThingDescription"];
                };
            };
        };
    };
    list_invocations_simulation_clear_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of clear. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_simulation_clear_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: {
            content: {
                "application/json": components["schemas"]["simulation_clear_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["simulation_clear_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["simulation_clear_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    get_property_simulation_devices_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of devices */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["simulation_devices_value"];
                    "text/event-stream": string;
                };
            };
        };
    };
    list_invocations_simulation_ground_truth_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of ground_truth. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_simulation_ground_truth_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["simulation_ground_truth_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["simulation_ground_truth_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["simulation_ground_truth_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    list_invocations_simulation_inject_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of inject. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_simulation_inject_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["simulation_inject_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["simulation_inject_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["simulation_inject_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    list_invocations_simulation_load_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of load. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_simulation_load_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["simulation_load_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["simulation_load_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["simulation_load_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    list_invocations_simulation_load_target_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of load_target. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_simulation_load_target_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["simulation_load_target_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["simulation_load_target_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["simulation_load_target_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    get_property_simulation_sample_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of sample */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["simulation_sample_value"];
                    "text/event-stream": string;
                };
            };
        };
    };
    get_property_simulation_target_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of target */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["simulation_target_value"];
                    "text/event-stream": string;
                };
            };
        };
    };
    get_property_simulation_truths_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of truths */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["simulation_truths_value"];
                };
            };
        };
    };
    list_invocations_simulation_unload_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of unload. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_simulation_unload_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: {
            content: {
                "application/json": components["schemas"]["simulation_unload_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["simulation_unload_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["simulation_unload_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    read_all_properties_simulation_properties_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": Record<string, never>;
                    "text/event-stream": string;
                };
            };
        };
    };
    query_all_actions_simulation_actions_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": {
                        [key: string]: components["schemas"]["InvocationSummary"][];
                    };
                };
            };
        };
    };
    things_simulation_simulation__get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ThingDescription"];
                };
            };
        };
    };
    list_invocations_camera_balance_for_light_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of balance_for_light. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_camera_balance_for_light_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: {
            content: {
                "application/json": components["schemas"]["camera_balance_for_light_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["camera_balance_for_light_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["camera_balance_for_light_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    get_property_camera_binning_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of binning */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["camera_binning_value"];
                };
            };
        };
    };
    set_property_camera_binning_put: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["camera_binning_value"];
            };
        };
        responses: {
            /** @description Property set successfully */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": unknown;
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    get_property_camera_bit_depth_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of bit_depth */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["camera_bit_depth_value"];
                };
            };
        };
    };
    set_property_camera_bit_depth_put: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["camera_bit_depth_value"];
            };
        };
        responses: {
            /** @description Property set successfully */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": unknown;
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    get_property_camera_capabilities_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of capabilities */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["camera_capabilities_value"];
                };
            };
        };
    };
    get_property_camera_config_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of config */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["camera_config_value"];
                };
            };
        };
    };
    set_property_camera_config_put: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["camera_config_value"];
            };
        };
        responses: {
            /** @description Property set successfully */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": unknown;
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    get_property_camera_configured_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of configured */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["camera_configured_value"];
                    "text/event-stream": string;
                };
            };
        };
    };
    get_property_camera_disconnected_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of disconnected */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["camera_disconnected_value"];
                    "text/event-stream": string;
                };
            };
        };
    };
    get_property_camera_exposure_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of exposure */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["camera_exposure_value"];
                };
            };
        };
    };
    set_property_camera_exposure_put: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["camera_exposure_value"];
            };
        };
        responses: {
            /** @description Property set successfully */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": unknown;
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    get_property_camera_frames_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of frames */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["camera_frames_value"];
                    "text/event-stream": string;
                };
            };
        };
    };
    get_property_camera_gain_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of gain */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["camera_gain_value"];
                };
            };
        };
    };
    set_property_camera_gain_put: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["camera_gain_value"];
            };
        };
        responses: {
            /** @description Property set successfully */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": unknown;
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    get_property_camera_last_frame_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of last_frame */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["camera_last_frame_value"];
                    "text/event-stream": string;
                };
            };
        };
    };
    get_property_camera_mode_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of mode */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["camera_mode_value"];
                };
            };
        };
    };
    set_property_camera_mode_put: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["camera_mode_value"];
            };
        };
        responses: {
            /** @description Property set successfully */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": unknown;
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    get_property_camera_pixel_format_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of pixel_format */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["camera_pixel_format_value"];
                };
            };
        };
    };
    get_property_camera_roi_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of roi */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["camera_roi_value"];
                };
            };
        };
    };
    set_property_camera_roi_put: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["camera_roi_value"];
            };
        };
        responses: {
            /** @description Property set successfully */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": unknown;
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    list_invocations_camera_start_streaming_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of start_streaming. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_camera_start_streaming_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: {
            content: {
                "application/json": components["schemas"]["camera_start_streaming_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["camera_start_streaming_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["camera_start_streaming_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    list_invocations_camera_stop_streaming_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of stop_streaming. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_camera_stop_streaming_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: {
            content: {
                "application/json": components["schemas"]["camera_stop_streaming_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["camera_stop_streaming_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["camera_stop_streaming_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    get_property_camera_streaming_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of streaming */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["camera_streaming_value"];
                    "text/event-stream": string;
                };
            };
        };
    };
    get_property_camera_white_balance_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of white_balance */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["camera_white_balance_value"];
                    "text/event-stream": string;
                };
            };
        };
    };
    set_property_camera_white_balance_put: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["camera_white_balance_value"];
            };
        };
        responses: {
            /** @description Property set successfully */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": unknown;
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    reset_camera_white_balance_reset_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": unknown;
                };
            };
        };
    };
    read_all_properties_camera_properties_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": Record<string, never>;
                    "text/event-stream": string;
                };
            };
        };
    };
    write_multiple_properties_camera_properties_put: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": Record<string, never>;
            };
        };
        responses: {
            /** @description Properties written */
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    query_all_actions_camera_actions_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": {
                        [key: string]: components["schemas"]["InvocationSummary"][];
                    };
                };
            };
        };
    };
    things_camera_camera__get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ThingDescription"];
                };
            };
        };
    };
    get_property_stage_alarm_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of alarm */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["stage_alarm_value"];
                    "text/event-stream": string;
                };
            };
        };
    };
    get_property_stage_capabilities_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of capabilities */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["stage_capabilities_value"];
                };
            };
        };
    };
    list_invocations_stage_halt_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of halt. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_stage_halt_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: {
            content: {
                "application/json": components["schemas"]["stage_halt_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["stage_halt_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["stage_halt_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    list_invocations_stage_home_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of home. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_stage_home_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: {
            content: {
                "application/json": components["schemas"]["stage_home_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["stage_home_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["stage_home_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    list_invocations_stage_jog_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of jog. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_stage_jog_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["stage_jog_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["stage_jog_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["stage_jog_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    list_invocations_stage_move_by_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of move_by. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_stage_move_by_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["stage_move_by_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["stage_move_by_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["stage_move_by_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    list_invocations_stage_move_to_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of move_to. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_stage_move_to_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["stage_move_to_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["stage_move_to_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["stage_move_to_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    get_property_stage_moving_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of moving */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["stage_moving_value"];
                    "text/event-stream": string;
                };
            };
        };
    };
    get_property_stage_position_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of position */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["stage_position_value"];
                    "text/event-stream": string;
                };
            };
        };
    };
    get_property_stage_speed_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of speed */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["stage_speed_value"];
                    "text/event-stream": string;
                };
            };
        };
    };
    set_property_stage_speed_put: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["stage_speed_value"];
            };
        };
        responses: {
            /** @description Property set successfully */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": unknown;
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    reset_stage_speed_reset_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": unknown;
                };
            };
        };
    };
    get_property_stage_state_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of state */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["stage_state_value"];
                    "text/event-stream": string;
                };
            };
        };
    };
    list_invocations_stage_stop_jog_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of stop_jog. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_stage_stop_jog_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: {
            content: {
                "application/json": components["schemas"]["stage_stop_jog_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["stage_stop_jog_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["stage_stop_jog_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    read_all_properties_stage_properties_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": Record<string, never>;
                    "text/event-stream": string;
                };
            };
        };
    };
    write_multiple_properties_stage_properties_put: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": Record<string, never>;
            };
        };
        responses: {
            /** @description Properties written */
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    query_all_actions_stage_actions_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": {
                        [key: string]: components["schemas"]["InvocationSummary"][];
                    };
                };
            };
        };
    };
    things_stage_stage__get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ThingDescription"];
                };
            };
        };
    };
    get_property_objective_catalogue_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of catalogue */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["objective_catalogue_value"];
                };
            };
        };
    };
    get_property_objective_current_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of current */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["objective_current_value"];
                    "text/event-stream": string;
                };
            };
        };
    };
    get_property_objective_fitted_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of fitted */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["objective_fitted_value"];
                };
            };
        };
    };
    set_property_objective_fitted_put: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["objective_fitted_value"];
            };
        };
        responses: {
            /** @description Property set successfully */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": unknown;
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    get_property_objective_objective_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of objective */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["objective_objective_value"];
                };
            };
        };
    };
    list_invocations_objective_remove_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of remove. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_objective_remove_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: {
            content: {
                "application/json": components["schemas"]["objective_remove_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["objective_remove_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["objective_remove_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    read_all_properties_objective_properties_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": Record<string, never>;
                    "text/event-stream": string;
                };
            };
        };
    };
    write_multiple_properties_objective_properties_put: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": Record<string, never>;
            };
        };
        responses: {
            /** @description Properties written */
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    query_all_actions_objective_actions_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": {
                        [key: string]: components["schemas"]["InvocationSummary"][];
                    };
                };
            };
        };
    };
    things_objective_objective__get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ThingDescription"];
                };
            };
        };
    };
    get_property_illumination_capabilities_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of capabilities */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["illumination_capabilities_value"];
                };
            };
        };
    };
    get_property_illumination_colour_temperature_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of colour_temperature */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["illumination_colour_temperature_value"];
                };
            };
        };
    };
    set_property_illumination_colour_temperature_put: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["illumination_colour_temperature_value"];
            };
        };
        responses: {
            /** @description Property set successfully */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": unknown;
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    get_property_illumination_intensity_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of intensity */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["illumination_intensity_value"];
                };
            };
        };
    };
    set_property_illumination_intensity_put: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["illumination_intensity_value"];
            };
        };
        responses: {
            /** @description Property set successfully */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": unknown;
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    get_property_illumination_on_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of on */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["illumination_on_value"];
                };
            };
        };
    };
    set_property_illumination_on_put: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["illumination_on_value"];
            };
        };
        responses: {
            /** @description Property set successfully */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": unknown;
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    get_property_illumination_state_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of state */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["illumination_state_value"];
                    "text/event-stream": string;
                };
            };
        };
    };
    read_all_properties_illumination_properties_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": Record<string, never>;
                    "text/event-stream": string;
                };
            };
        };
    };
    write_multiple_properties_illumination_properties_put: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": Record<string, never>;
            };
        };
        responses: {
            /** @description Properties written */
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    things_illumination_illumination__get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ThingDescription"];
                };
            };
        };
    };
    get_property_preview_defaults_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of defaults */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["preview_defaults_value"];
                    "text/event-stream": string;
                };
            };
        };
    };
    set_property_preview_defaults_put: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["preview_defaults_value"];
            };
        };
        responses: {
            /** @description Property set successfully */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": unknown;
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    reset_preview_defaults_reset_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": unknown;
                };
            };
        };
    };
    get_property_preview_sessions_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of sessions */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["preview_sessions_value"];
                };
            };
        };
    };
    get_property_preview_statistics_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of statistics */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["preview_statistics_value"];
                    "text/event-stream": string;
                };
            };
        };
    };
    get_property_preview_statistics_region_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of statistics_region */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["preview_statistics_region_value"];
                };
            };
        };
    };
    set_property_preview_statistics_region_put: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["preview_statistics_region_value"];
            };
        };
        responses: {
            /** @description Property set successfully */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": unknown;
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    stream_preview_stream_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/octet-stream": unknown;
                };
            };
        };
    };
    read_all_properties_preview_properties_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": Record<string, never>;
                    "text/event-stream": string;
                };
            };
        };
    };
    write_multiple_properties_preview_properties_put: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": Record<string, never>;
            };
        };
        responses: {
            /** @description Properties written */
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    things_preview_preview__get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ThingDescription"];
                };
            };
        };
    };
    get_property_jobs_active_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of active */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["jobs_active_value"];
                    "text/event-stream": string;
                };
            };
        };
    };
    list_invocations_jobs_cancel_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of cancel. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_jobs_cancel_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["jobs_cancel_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["jobs_cancel_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["jobs_cancel_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    subscribe_event_jobs_changed_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Server-sent events */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "text/event-stream": string;
                };
            };
        };
    };
    list_invocations_jobs_get_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of get. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_jobs_get_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["jobs_get_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["jobs_get_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["jobs_get_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    list_invocations_jobs_list_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of list. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_jobs_list_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["jobs_list_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["jobs_list_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["jobs_list_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    read_all_properties_jobs_properties_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": Record<string, never>;
                    "text/event-stream": string;
                };
            };
        };
    };
    query_all_actions_jobs_actions_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": {
                        [key: string]: components["schemas"]["InvocationSummary"][];
                    };
                };
            };
        };
    };
    subscribe_all_events_jobs_events_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Server-sent events */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "text/event-stream": string;
                };
            };
        };
    };
    things_jobs_jobs__get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ThingDescription"];
                };
            };
        };
    };
    list_invocations_capture_capture_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of capture. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_capture_capture_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["capture_capture_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["capture_capture_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["capture_capture_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    get_property_capture_last_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of last */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["capture_last_value"];
                    "text/event-stream": string;
                };
            };
        };
    };
    read_all_properties_capture_properties_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": Record<string, never>;
                    "text/event-stream": string;
                };
            };
        };
    };
    query_all_actions_capture_actions_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": {
                        [key: string]: components["schemas"]["InvocationSummary"][];
                    };
                };
            };
        };
    };
    things_capture_capture__get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ThingDescription"];
                };
            };
        };
    };
    list_invocations_datasets_artifacts_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of artifacts. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_datasets_artifacts_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["datasets_artifacts_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["datasets_artifacts_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["datasets_artifacts_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    subscribe_event_datasets_changed_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Server-sent events */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "text/event-stream": string;
                };
            };
        };
    };
    list_invocations_datasets_create_project_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of create_project. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_datasets_create_project_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["datasets_create_project_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["datasets_create_project_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["datasets_create_project_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    list_invocations_datasets_delete_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of delete. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_datasets_delete_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["datasets_delete_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["datasets_delete_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["datasets_delete_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    list_invocations_datasets_delete_project_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of delete_project. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_datasets_delete_project_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["datasets_delete_project_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["datasets_delete_project_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["datasets_delete_project_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    list_invocations_datasets_export_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of export. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_datasets_export_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["datasets_export_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["datasets_export_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["datasets_export_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    list_invocations_datasets_frames_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of frames. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_datasets_frames_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["datasets_frames_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["datasets_frames_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["datasets_frames_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    list_invocations_datasets_get_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of get. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_datasets_get_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["datasets_get_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["datasets_get_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["datasets_get_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    list_invocations_datasets_import_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of import. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_datasets_import_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["datasets_import_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["datasets_import_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["datasets_import_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    list_invocations_datasets_list_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of list. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_datasets_list_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["datasets_list_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["datasets_list_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["datasets_list_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    get_property_datasets_projects_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of projects */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["datasets_projects_value"];
                };
            };
        };
    };
    list_invocations_datasets_rename_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of rename. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_datasets_rename_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["datasets_rename_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["datasets_rename_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["datasets_rename_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    list_invocations_datasets_rename_project_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of rename_project. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_datasets_rename_project_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["datasets_rename_project_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["datasets_rename_project_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["datasets_rename_project_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    read_all_properties_datasets_properties_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": Record<string, never>;
                    "text/event-stream": string;
                };
            };
        };
    };
    query_all_actions_datasets_actions_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": {
                        [key: string]: components["schemas"]["InvocationSummary"][];
                    };
                };
            };
        };
    };
    subscribe_all_events_datasets_events_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Server-sent events */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "text/event-stream": string;
                };
            };
        };
    };
    things_datasets_datasets__get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ThingDescription"];
                };
            };
        };
    };
    list_invocations_autofocus_autofocus_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of autofocus. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_autofocus_autofocus_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["autofocus_autofocus_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["autofocus_autofocus_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["autofocus_autofocus_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    get_property_autofocus_last_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of last */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["autofocus_last_value"];
                    "text/event-stream": string;
                };
            };
        };
    };
    read_all_properties_autofocus_properties_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": Record<string, never>;
                    "text/event-stream": string;
                };
            };
        };
    };
    query_all_actions_autofocus_actions_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": {
                        [key: string]: components["schemas"]["InvocationSummary"][];
                    };
                };
            };
        };
    };
    things_autofocus_autofocus__get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ThingDescription"];
                };
            };
        };
    };
    get_property_scan_last_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of last */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["scan_last_value"];
                    "text/event-stream": string;
                };
            };
        };
    };
    list_invocations_scan_pause_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of pause. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_scan_pause_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: {
            content: {
                "application/json": components["schemas"]["scan_pause_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["scan_pause_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["scan_pause_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    get_property_scan_plan_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of plan */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["scan_plan_value"];
                };
            };
        };
    };
    list_invocations_scan_preview_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of preview. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_scan_preview_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["scan_preview_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["scan_preview_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["scan_preview_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    subscribe_event_scan_progress_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Server-sent events */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "text/event-stream": string;
                };
            };
        };
    };
    list_invocations_scan_resume_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of resume. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_scan_resume_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: {
            content: {
                "application/json": components["schemas"]["scan_resume_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["scan_resume_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["scan_resume_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    get_property_scan_running_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of running */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["scan_running_value"];
                    "text/event-stream": string;
                };
            };
        };
    };
    list_invocations_scan_scan_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of scan. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_scan_scan_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["scan_scan_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["scan_scan_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["scan_scan_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    read_all_properties_scan_properties_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": Record<string, never>;
                    "text/event-stream": string;
                };
            };
        };
    };
    query_all_actions_scan_actions_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": {
                        [key: string]: components["schemas"]["InvocationSummary"][];
                    };
                };
            };
        };
    };
    subscribe_all_events_scan_events_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Server-sent events */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "text/event-stream": string;
                };
            };
        };
    };
    things_scan_scan__get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ThingDescription"];
                };
            };
        };
    };
    list_invocations_calibration_choose_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of choose. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_calibration_choose_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["calibration_choose_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["calibration_choose_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["calibration_choose_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    list_invocations_calibration_colour_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of colour. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_calibration_colour_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["calibration_colour_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["calibration_colour_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["calibration_colour_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    get_property_calibration_current_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of current */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["calibration_current_value"];
                };
            };
        };
    };
    list_invocations_calibration_dark_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of dark. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_calibration_dark_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["calibration_dark_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["calibration_dark_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["calibration_dark_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    list_invocations_calibration_flat_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of flat. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_calibration_flat_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["calibration_flat_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["calibration_flat_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["calibration_flat_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    list_invocations_calibration_pixel_size_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of pixel_size. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_calibration_pixel_size_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["calibration_pixel_size_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["calibration_pixel_size_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["calibration_pixel_size_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    get_property_calibration_sets_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of sets */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["calibration_sets_value"];
                };
            };
        };
    };
    get_property_calibration_steps_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of steps */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["calibration_steps_value"];
                };
            };
        };
    };
    read_all_properties_calibration_properties_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": Record<string, never>;
                    "text/event-stream": string;
                };
            };
        };
    };
    query_all_actions_calibration_actions_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": {
                        [key: string]: components["schemas"]["InvocationSummary"][];
                    };
                };
            };
        };
    };
    things_calibration_calibration__get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ThingDescription"];
                };
            };
        };
    };
    get_property_pipeline_catalogue_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of catalogue */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["pipeline_catalogue_value"];
                };
            };
        };
    };
    list_invocations_pipeline_check_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of check. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_pipeline_check_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["pipeline_check_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["pipeline_check_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["pipeline_check_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    list_invocations_pipeline_delete_recipe_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of delete_recipe. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_pipeline_delete_recipe_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["pipeline_delete_recipe_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["pipeline_delete_recipe_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["pipeline_delete_recipe_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    list_invocations_pipeline_get_recipe_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of get_recipe. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_pipeline_get_recipe_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["pipeline_get_recipe_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["pipeline_get_recipe_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["pipeline_get_recipe_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    get_property_pipeline_recipes_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of recipes */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["pipeline_recipes_value"];
                };
            };
        };
    };
    list_invocations_pipeline_results_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of results. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_pipeline_results_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["pipeline_results_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["pipeline_results_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["pipeline_results_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    list_invocations_pipeline_run_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of run. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_pipeline_run_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["pipeline_run_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["pipeline_run_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["pipeline_run_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    list_invocations_pipeline_save_recipe_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of save_recipe. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_pipeline_save_recipe_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["pipeline_save_recipe_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["pipeline_save_recipe_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["pipeline_save_recipe_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    read_all_properties_pipeline_properties_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": Record<string, never>;
                    "text/event-stream": string;
                };
            };
        };
    };
    query_all_actions_pipeline_actions_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": {
                        [key: string]: components["schemas"]["InvocationSummary"][];
                    };
                };
            };
        };
    };
    things_pipeline_pipeline__get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ThingDescription"];
                };
            };
        };
    };
    subscribe_event_status_changed_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Server-sent events */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "text/event-stream": string;
                };
            };
        };
    };
    get_property_status_status_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of status */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["status_status_value"];
                    "text/event-stream": string;
                };
            };
        };
    };
    read_all_properties_status_properties_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": Record<string, never>;
                    "text/event-stream": string;
                };
            };
        };
    };
    subscribe_all_events_status_events_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Server-sent events */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "text/event-stream": string;
                };
            };
        };
    };
    things_status_status__get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ThingDescription"];
                };
            };
        };
    };
    get_property_logs_files_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of files */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["logs_files_value"];
                };
            };
        };
    };
    get_property_logs_filter_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of filter */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["logs_filter_value"];
                };
            };
        };
    };
    subscribe_event_logs_record_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Server-sent events */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "text/event-stream": string;
                };
            };
        };
    };
    get_property_logs_ring_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of ring */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["logs_ring_value"];
                };
            };
        };
    };
    list_invocations_logs_search_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of search. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_logs_search_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["logs_search_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["logs_search_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["logs_search_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    read_all_properties_logs_properties_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": Record<string, never>;
                    "text/event-stream": string;
                };
            };
        };
    };
    query_all_actions_logs_actions_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": {
                        [key: string]: components["schemas"]["InvocationSummary"][];
                    };
                };
            };
        };
    };
    subscribe_all_events_logs_events_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Server-sent events */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "text/event-stream": string;
                };
            };
        };
    };
    things_logs_logs__get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ThingDescription"];
                };
            };
        };
    };
    subscribe_event_settings_changed_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Server-sent events */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "text/event-stream": string;
                };
            };
        };
    };
    list_invocations_settings_set_log_filter_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of set_log_filter. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_settings_set_log_filter_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["settings_set_log_filter_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["settings_set_log_filter_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["settings_set_log_filter_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    list_invocations_settings_set_roots_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of set_roots. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_settings_set_roots_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["settings_set_roots_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["settings_set_roots_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["settings_set_roots_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    get_property_settings_settings_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of settings */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["settings_settings_value"];
                };
            };
        };
    };
    read_all_properties_settings_properties_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": Record<string, never>;
                    "text/event-stream": string;
                };
            };
        };
    };
    query_all_actions_settings_actions_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": {
                        [key: string]: components["schemas"]["InvocationSummary"][];
                    };
                };
            };
        };
    };
    subscribe_all_events_settings_events_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Server-sent events */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "text/event-stream": string;
                };
            };
        };
    };
    things_settings_settings__get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ThingDescription"];
                };
            };
        };
    };
    query_all_actions_power_actions_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": {
                        [key: string]: components["schemas"]["InvocationSummary"][];
                    };
                };
            };
        };
    };
    list_invocations_power_confirm_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of confirm. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_power_confirm_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["power_confirm_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["power_confirm_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["power_confirm_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    list_invocations_power_request_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of request. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_power_request_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["power_request_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["power_request_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["power_request_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    read_all_properties_power_properties_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": Record<string, never>;
                    "text/event-stream": string;
                };
            };
        };
    };
    things_power_power__get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ThingDescription"];
                };
            };
        };
    };
    list_invocations_extensions_act_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of act. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_extensions_act_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["extensions_act_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["extensions_act_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["extensions_act_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    list_invocations_extensions_disable_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of disable. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_extensions_disable_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["extensions_disable_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["extensions_disable_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["extensions_disable_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    list_invocations_extensions_enable_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of enable. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_extensions_enable_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["extensions_enable_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["extensions_enable_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["extensions_enable_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    get_property_extensions_installed_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of installed */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["extensions_installed_value"];
                };
            };
        };
    };
    get_property_extensions_panels_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of panels */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["extensions_panels_value"];
                };
            };
        };
    };
    get_property_extensions_pending_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of pending */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["extensions_pending_value"];
                };
            };
        };
    };
    get_property_extensions_plan_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of plan */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["extensions_plan_value"];
                };
            };
        };
    };
    list_invocations_extensions_remove_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of remove. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_extensions_remove_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["extensions_remove_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["extensions_remove_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["extensions_remove_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    read_all_properties_extensions_properties_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": Record<string, never>;
                    "text/event-stream": string;
                };
            };
        };
    };
    query_all_actions_extensions_actions_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": {
                        [key: string]: components["schemas"]["InvocationSummary"][];
                    };
                };
            };
        };
    };
    things_extensions_extensions__get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ThingDescription"];
                };
            };
        };
    };
    get_property_workflows_catalogue_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of catalogue */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["workflows_catalogue_value"];
                };
            };
        };
    };
    list_invocations_workflows_run_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of run. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_workflows_run_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["workflows_run_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["workflows_run_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["workflows_run_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    read_all_properties_workflows_properties_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": Record<string, never>;
                    "text/event-stream": string;
                };
            };
        };
    };
    query_all_actions_workflows_actions_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": {
                        [key: string]: components["schemas"]["InvocationSummary"][];
                    };
                };
            };
        };
    };
    things_workflows_workflows__get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ThingDescription"];
                };
            };
        };
    };
    list_invocations_workspace_annotations_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of annotations. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_workspace_annotations_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["workspace_annotations_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["workspace_annotations_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["workspace_annotations_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    subscribe_event_workspace_changed_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Server-sent events */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "text/event-stream": string;
                };
            };
        };
    };
    list_invocations_workspace_delete_annotations_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of delete_annotations. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_workspace_delete_annotations_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["workspace_delete_annotations_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["workspace_delete_annotations_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["workspace_delete_annotations_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    list_invocations_workspace_measure_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of measure. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_workspace_measure_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["workspace_measure_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["workspace_measure_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["workspace_measure_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    list_invocations_workspace_save_annotations_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of save_annotations. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_workspace_save_annotations_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["workspace_save_annotations_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["workspace_save_annotations_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["workspace_save_annotations_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    query_all_actions_workspace_actions_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": {
                        [key: string]: components["schemas"]["InvocationSummary"][];
                    };
                };
            };
        };
    };
    subscribe_all_events_workspace_events_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Server-sent events */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "text/event-stream": string;
                };
            };
        };
    };
    things_workspace_workspace__get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ThingDescription"];
                };
            };
        };
    };
    list_invocations_reports_delete_template_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of delete_template. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_reports_delete_template_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["reports_delete_template_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["reports_delete_template_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["reports_delete_template_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    list_invocations_reports_get_template_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of get_template. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_reports_get_template_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["reports_get_template_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["reports_get_template_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["reports_get_template_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    list_invocations_reports_make_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of make. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_reports_make_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["reports_make_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["reports_make_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["reports_make_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    list_invocations_reports_save_template_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A list of every invocation of save_template. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvocationSummary"][];
                };
            };
        };
    };
    start_action_reports_save_template_post: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["reports_save_template_input"];
            };
        };
        responses: {
            /** @description Action completed. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["reports_save_template_output"];
                };
            };
            /** @description Action has been invoked (and may still be running). */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["reports_save_template_invocation"];
                };
            };
            /** @description Validation Error */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HTTPValidationError"];
                };
            };
        };
    };
    get_property_reports_templates_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Value of templates */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["reports_templates_value"];
                };
            };
        };
    };
    read_all_properties_reports_properties_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": Record<string, never>;
                    "text/event-stream": string;
                };
            };
        };
    };
    query_all_actions_reports_actions_get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": {
                        [key: string]: components["schemas"]["InvocationSummary"][];
                    };
                };
            };
        };
    };
    things_reports_reports__get: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Successful Response */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ThingDescription"];
                };
            };
        };
    };
}
