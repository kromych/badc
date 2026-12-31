
warn_dead_store.aarch64:	file format elf64-littleaarch64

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

<dead_initializer>:
               	mov	x0, #0x1                // =1
               	ret

<self_referencing_rhs>:
               	mov	x0, #0x6                // =6
               	ret

<store_consumed_after_branch_is_silenced>:
               	cmp	w0, #0x0
               	mov	x16, #0x2               // =2
               	mov	x17, #0x1               // =1
               	csel	x0, x16, x17, ne
               	ret

<address_escapes_silences>:
               	mov	x0, #0x1                // =1
               	ret

<block_local_dies>:
               	mov	x0, #0x1                // =1
               	ret

<shadowed_outer_is_read>:
               	add	x0, x0, #0x1
               	add	x0, x0, #0x1
               	ret

<main>:
               	mov	x0, #0xe                // =14
               	ret
