
range_unproved_comparisons_stay.aarch64:	file format elf64-littleaarch64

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
               	adrp	x3, <page>
               	mov	x1, #0x100              // =256
               	str	x1, [x3, #0x20]
               	adrp	x2, <page>
               	str	x1, [x2, #0x28]
               	adrp	x4, <page>
               	mov	x0, #0x0                // =0
               	str	x0, [x4, #0x30]
               	ldr	x3, [x3, #0x20]
               	and	x5, x3, #0xff
               	cbnz	w5, <addr>
               	cbnz	x3, <addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	x3, [x2, #0x28]
               	cmp	w3, #0x2
               	b.eq	<addr>
               	cmp	x3, #0x2
               	b.hi	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x5, #0x5                // =5
               	str	x5, [sp, #0x8]
               	add	x3, sp, #0x8
               	str	x3, [x4, #0x30]
               	ldr	x4, [sp, #0x8]
               	cmp	x4, #0x64
               	b.ge	<addr>
               	str	x1, [x3]
               	ldr	x1, [sp, #0x8]
               	cmp	x1, #0x64
               	b.ge	<addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	x1, [x2, #0x28]
               	cbz	x1, <addr>
               	sub	x1, x1, #0x11
               	cmn	x1, #0x11
               	b.ls	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	x1, [x2, #0x28]
               	cbz	x1, <addr>
               	lsl	x1, x1, #55
               	tbnz	x1, #0x3f, <addr>
               	mov	x0, x5
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
