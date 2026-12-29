
arrays_beside_other_members.aarch64:	file format elf64-littleaarch64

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

<fill>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x30
               	add	x2, sp, #0x8
               	str	wzr, [sp, #0x28]
               	ldrsw	x1, [sp, #0x28]
               	cmp	w1, #0x8
               	b.ge	<addr>
               	add	x3, x1, x1, lsl #2
               	str	w3, [x2, x1, lsl #2]
               	ldrsw	x1, [sp, #0x28]
               	add	x1, x1, #0x1
               	str	w1, [sp, #0x28]
               	ldrsw	x1, [sp, #0x28]
               	cmp	w1, #0x8
               	b.lt	<addr>
               	add	x1, sp, #0x8
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x20
               	mov	x0, sp
               	mov	x1, #0x5                // =5
               	bl	<addr>
               	ldpsw	x0, x1, [sp]
               	add	x0, x1, x0, lsl #1
               	ldrsw	x1, [sp, #0x8]
               	add	x0, x1, x0, lsl #1
               	ldrsw	x1, [sp, #0xc]
               	add	x0, x1, x0, lsl #1
               	ldrsw	x1, [sp, #0x10]
               	add	x0, x1, x0, lsl #1
               	ldrsw	x1, [sp, #0x14]
               	add	x0, x1, x0, lsl #1
               	ldrsw	x1, [sp, #0x18]
               	add	x0, x1, x0, lsl #1
               	ldrsw	x1, [sp, #0x1c]
               	add	x0, x1, x0, lsl #1
               	sxtw	x2, w0
               	cmp	w2, #0x4d3
               	b.ne	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x20]
               	cmp	w0, #0x0
               	cset	x0, ne
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x3, #0x4d3              // =1235
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	b	<addr>
