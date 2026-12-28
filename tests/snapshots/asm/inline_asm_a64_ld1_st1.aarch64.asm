
inline_asm_a64_ld1_st1.aarch64:	file format elf64-littleaarch64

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
               	sub	sp, sp, #0x40
               	mov	x16, #0x2a              // =42
               	add	x17, sp, #0x30
               	dup	v0.4s, w16
               	st1	{ v0.4s }, [x17]
               	ld1	{ v1.4s }, [x17]
               	mov	w0, v1.s[3]
               	cmp	w0, #0x2a
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x16, #0x7               // =7
               	str	x16, [sp]
               	mov	x16, #0x2a              // =42
               	str	x16, [sp, #0x8]
               	add	x16, sp, #0x20
               	str	x16, [sp, #0x10]
               	ldr	x1, [sp]
               	ldr	x2, [sp, #0x8]
               	ldr	x3, [sp, #0x10]
               	dup	v0.4s, w1
               	dup	v1.4s, w2
               	st1	{ v0.4s, v1.4s }, [x3]
               	ld1	{ v2.4s, v3.4s }, [x3]
               	mov	w0, v3.s[0]
               	cmp	w0, #0x2a
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x2a               // =42
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
