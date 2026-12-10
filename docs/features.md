# Feature checklist

**214 of 233 actions passed (91.8%). 19 to go.**

A checked box means the Rust command passed a local test against Plane MCP. The test checks the API calls and the result. An empty box means the action still needs a passing test.

This list covers the development branch. [See releases](https://github.com/nguyenhuy158/planecli/releases) for the version you can install. [Run the tests](test.md) to update this list.

## workitem-attachment (0/5)

- [ ] `planecli workitem-attachment list`
- [ ] `planecli workitem-attachment read`
- [ ] `planecli workitem-attachment download-url`
- [ ] `planecli workitem-attachment upload-from-url`
- [ ] `planecli workitem-attachment delete`

## workitem-property (0/14)

- [ ] `planecli workitem-property list`
- [ ] `planecli workitem-property retrieve`
- [ ] `planecli workitem-property create`
- [ ] `planecli workitem-property update`
- [ ] `planecli workitem-property delete`
- [ ] `planecli workitem-property manage-type-properties`
- [ ] `planecli workitem-property list-options`
- [ ] `planecli workitem-property retrieve-option`
- [ ] `planecli workitem-property create-option`
- [ ] `planecli workitem-property update-option`
- [ ] `planecli workitem-property delete-option`
- [ ] `planecli workitem-property get-value`
- [ ] `planecli workitem-property set-value`
- [ ] `planecli workitem-property delete-value`

## collection (13/13)

- [x] `planecli collection list`
- [x] `planecli collection retrieve`
- [x] `planecli collection create`
- [x] `planecli collection update`
- [x] `planecli collection delete`
- [x] `planecli collection list-pages`
- [x] `planecli collection search-pages`
- [x] `planecli collection add-pages`
- [x] `planecli collection remove-page`
- [x] `planecli collection list-members`
- [x] `planecli collection add-member`
- [x] `planecli collection update-member`
- [x] `planecli collection remove-member`

## customer (7/7)

- [x] `planecli customer list`
- [x] `planecli customer retrieve`
- [x] `planecli customer create`
- [x] `planecli customer update`
- [x] `planecli customer delete`
- [x] `planecli customer list-workitems`
- [x] `planecli customer manage-workitems`

## customer-property (7/7)

- [x] `planecli customer-property list`
- [x] `planecli customer-property retrieve`
- [x] `planecli customer-property create`
- [x] `planecli customer-property update`
- [x] `planecli customer-property delete`
- [x] `planecli customer-property get-values`
- [x] `planecli customer-property set-values`

## customer-request (5/5)

- [x] `planecli customer-request list`
- [x] `planecli customer-request retrieve`
- [x] `planecli customer-request create`
- [x] `planecli customer-request update`
- [x] `planecli customer-request delete`

## cycle (11/11)

- [x] `planecli cycle list`
- [x] `planecli cycle retrieve`
- [x] `planecli cycle create`
- [x] `planecli cycle update`
- [x] `planecli cycle delete`
- [x] `planecli cycle list-workitems`
- [x] `planecli cycle manage-workitems`
- [x] `planecli cycle transfer-workitems`
- [x] `planecli cycle complete`
- [x] `planecli cycle archive`
- [x] `planecli cycle unarchive`

## dashboard (14/14)

- [x] `planecli dashboard list`
- [x] `planecli dashboard retrieve`
- [x] `planecli dashboard create`
- [x] `planecli dashboard update`
- [x] `planecli dashboard delete`
- [x] `planecli dashboard copy`
- [x] `planecli dashboard list-widget-types`
- [x] `planecli dashboard list-widgets`
- [x] `planecli dashboard retrieve-widget`
- [x] `planecli dashboard create-widget`
- [x] `planecli dashboard update-widget`
- [x] `planecli dashboard delete-widget`
- [x] `planecli dashboard get-chart`
- [x] `planecli dashboard get-charts`

## get-pql-reference (1/1)

- [x] `planecli get-pql-reference read`

## initiative (10/10)

- [x] `planecli initiative list`
- [x] `planecli initiative retrieve`
- [x] `planecli initiative create`
- [x] `planecli initiative update`
- [x] `planecli initiative delete`
- [x] `planecli initiative list-projects`
- [x] `planecli initiative add-projects`
- [x] `planecli initiative remove-projects`
- [x] `planecli initiative list-workitems`
- [x] `planecli initiative manage-workitems`

## intake (5/5)

- [x] `planecli intake list`
- [x] `planecli intake retrieve`
- [x] `planecli intake create`
- [x] `planecli intake update`
- [x] `planecli intake delete`

## label (5/5)

- [x] `planecli label list`
- [x] `planecli label retrieve`
- [x] `planecli label create`
- [x] `planecli label update`
- [x] `planecli label delete`

## member (9/9)

- [x] `planecli member me`
- [x] `planecli member list-workspace`
- [x] `planecli member list-project`
- [x] `planecli member list-roles`
- [x] `planecli member retrieve-role`
- [x] `planecli member add-to-project`
- [x] `planecli member change-project-role`
- [x] `planecli member remove-from-project`
- [x] `planecli member change-workspace-role`

## milestone (7/7)

- [x] `planecli milestone list`
- [x] `planecli milestone retrieve`
- [x] `planecli milestone create`
- [x] `planecli milestone update`
- [x] `planecli milestone delete`
- [x] `planecli milestone list-workitems`
- [x] `planecli milestone manage-workitems`

## module (9/9)

- [x] `planecli module list`
- [x] `planecli module retrieve`
- [x] `planecli module create`
- [x] `planecli module update`
- [x] `planecli module delete`
- [x] `planecli module list-workitems`
- [x] `planecli module manage-workitems`
- [x] `planecli module archive`
- [x] `planecli module unarchive`

## page (10/10)

- [x] `planecli page list`
- [x] `planecli page retrieve`
- [x] `planecli page create`
- [x] `planecli page update`
- [x] `planecli page archive`
- [x] `planecli page delete`
- [x] `planecli page set-collection`
- [x] `planecli page list-workitem-pages`
- [x] `planecli page attach-to-workitem`
- [x] `planecli page detach-from-workitem`

## project (10/10)

- [x] `planecli project list`
- [x] `planecli project retrieve`
- [x] `planecli project create`
- [x] `planecli project update`
- [x] `planecli project delete`
- [x] `planecli project archive`
- [x] `planecli project unarchive`
- [x] `planecli project worklog-summary`
- [x] `planecli project get-features`
- [x] `planecli project update-features`

## project-estimate (9/9)

- [x] `planecli project-estimate retrieve`
- [x] `planecli project-estimate create`
- [x] `planecli project-estimate update`
- [x] `planecli project-estimate delete`
- [x] `planecli project-estimate link`
- [x] `planecli project-estimate list-points`
- [x] `planecli project-estimate create-points`
- [x] `planecli project-estimate update-point`
- [x] `planecli project-estimate delete-point`

## release (9/9)

- [x] `planecli release list`
- [x] `planecli release retrieve`
- [x] `planecli release create`
- [x] `planecli release update`
- [x] `planecli release delete`
- [x] `planecli release get-changelog`
- [x] `planecli release update-changelog`
- [x] `planecli release list-workitems`
- [x] `planecli release manage-workitems`

## release-label (6/6)

- [x] `planecli release-label list`
- [x] `planecli release-label create`
- [x] `planecli release-label update`
- [x] `planecli release-label delete`
- [x] `planecli release-label attach`
- [x] `planecli release-label detach`

## release-tag (5/5)

- [x] `planecli release-tag list`
- [x] `planecli release-tag retrieve`
- [x] `planecli release-tag create`
- [x] `planecli release-tag update`
- [x] `planecli release-tag delete`

## state (5/5)

- [x] `planecli state list`
- [x] `planecli state retrieve`
- [x] `planecli state create`
- [x] `planecli state update`
- [x] `planecli state delete`

## template (4/4)

- [x] `planecli template list`
- [x] `planecli template create`
- [x] `planecli template update`
- [x] `planecli template delete`

## view (5/5)

- [x] `planecli view list`
- [x] `planecli view retrieve`
- [x] `planecli view create`
- [x] `planecli view update`
- [x] `planecli view delete`

## work-log (4/4)

- [x] `planecli work-log list`
- [x] `planecli work-log create`
- [x] `planecli work-log update`
- [x] `planecli work-log delete`

## workitem (13/13)

- [x] `planecli workitem list`
- [x] `planecli workitem list-archived`
- [x] `planecli workitem retrieve`
- [x] `planecli workitem retrieve-by-identifier`
- [x] `planecli workitem search`
- [x] `planecli workitem count`
- [x] `planecli workitem create`
- [x] `planecli workitem update`
- [x] `planecli workitem delete`
- [x] `planecli workitem archive`
- [x] `planecli workitem manage-assignee`
- [x] `planecli workitem manage-label`
- [x] `planecli workitem read-description-image`

## workitem-activity (2/2)

- [x] `planecli workitem-activity list`
- [x] `planecli workitem-activity retrieve`

## workitem-comment (5/5)

- [x] `planecli workitem-comment list`
- [x] `planecli workitem-comment retrieve`
- [x] `planecli workitem-comment create`
- [x] `planecli workitem-comment update`
- [x] `planecli workitem-comment delete`

## workitem-link (5/5)

- [x] `planecli workitem-link list`
- [x] `planecli workitem-link retrieve`
- [x] `planecli workitem-link create`
- [x] `planecli workitem-link update`
- [x] `planecli workitem-link delete`

## workitem-relation (7/7)

- [x] `planecli workitem-relation list`
- [x] `planecli workitem-relation create`
- [x] `planecli workitem-relation delete`
- [x] `planecli workitem-relation list-definitions`
- [x] `planecli workitem-relation create-definition`
- [x] `planecli workitem-relation update-definition`
- [x] `planecli workitem-relation delete-definition`

## workitem-subscriber (2/2)

- [x] `planecli workitem-subscriber list`
- [x] `planecli workitem-subscriber manage`

## workitem-type (7/7)

- [x] `planecli workitem-type list`
- [x] `planecli workitem-type retrieve`
- [x] `planecli workitem-type resolve`
- [x] `planecli workitem-type create`
- [x] `planecli workitem-type update`
- [x] `planecli workitem-type delete`
- [x] `planecli workitem-type import-to-project`

## workspace (3/3)

- [x] `planecli workspace retrieve`
- [x] `planecli workspace get-features`
- [x] `planecli workspace update-features`
