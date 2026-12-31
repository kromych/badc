
assert_writes_to_stderr_and_aborts.aarch64:	file format elf64-littleaarch64

Disassembly of section .text:

<_start>:
               	mov	x29, #0x0               // =0
               	add	x2, x0, #0x0
               	mov	x0, sp
               	mov	x1, <entry_off>
               	movk	x1, #0x0, lsl #16
               	b	<addr>
               	brk	#0x1
               	brk	#0x1

<__c5_assert_fail>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	mov	x4, x2
               	adrp	x2, <page>
               	ldr	x2, [x2, <lo12>]
               	ldr	x2, [x2]
               	mov	x3, x1
               	mov	x16, x2
               	mov	x2, x0
               	mov	x0, x16
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x5, #0xe                // =14
               	bl	<addr>
               	bl	<addr>
               	brk	#0x1

<on_abort>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	cmp	w0, #0x6
               	mov	x17, #0x3               // =3
               	csel	x0, xzr, x17, eq
               	bl	<addr>
               	brk	#0x1

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	mov	x0, #0x6                // =6
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	cmn	x0, #0x1
               	b.ne	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x3, #0xe                // =14
               	bl	<addr>
               	brk	#0x1
