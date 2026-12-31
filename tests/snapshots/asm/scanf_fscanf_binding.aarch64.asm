
scanf_fscanf_binding.aarch64:	file format elf64-littleaarch64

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

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp]
               	str	wzr, [sp, #0x8]
               	mov	x17, #0x869f            // =34463
               	movk	x17, #0x1, lsl #16
               	cmp	w0, w17
               	b.le	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, sp
               	bl	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldr	x0, [x0]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x2, sp, #0x8
               	bl	<addr>
               	ldrsw	x0, [sp]
               	ldrsw	x1, [sp, #0x8]
               	add	x0, x0, x1
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
