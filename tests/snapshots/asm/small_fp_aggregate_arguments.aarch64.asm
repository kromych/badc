
small_fp_aggregate_arguments.aarch64:	file format elf64-littleaarch64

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
               	mov	x1, sp
               	mov	x0, #0x0                // =0
               	mov	x2, #0x41               // =65
               	str	x2, [sp]
               	fmov	s0, #2.50000000
               	str	s0, [sp, #0x4]
               	add	x2, sp, #0x8
               	ldr	x16, [x1]
               	str	x16, [x2]
               	ldr	x1, [sp, #0x8]
               	and	x1, x1, #0xffffffff000000ff
               	mov	x17, #0x41              // =65
               	movk	x17, #0x4020, lsl #48
               	cmp	x1, x17
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	fmov	s0, #3.00000000
               	fmov	s1, #4.00000000
               	stp	s0, s1, [sp, #0x8]
               	ldr	x1, [sp, #0x8]
               	mov	x17, #0x40400000        // =1077936128
               	movk	x17, #0x4080, lsl #48
               	cmp	x1, x17
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
