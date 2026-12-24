
copy_out_of_an_object_in_a_reused_frame_cell.x64:	file format elf64-x86-64

Disassembly of section .text:

<_start>:
               	xorl	%ebp, %ebp
               	movq	%rsp, %rdi
               	movl	$<entry_off>, %esi
               	callq	<addr>
               	ud2
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3

<copy_second>:
               	subq	$0x18, %rsp
               	leaq	<rip>, %rax # <addr>
               	movq	%rax, 0x8(%rsp)
               	leaq	(%rsp), %rax
               	leaq	<rip>, %rcx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	leaq	<rip>, %rcx # <addr>
               	addq	$0x8, %rax
               	movq	(%rax), %r10
               	movq	%r10, (%rcx)
               	addq	$0x18, %rsp
               	retq

<main>:
               	pushq	%rax
               	callq	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	movl	$0x1, %eax
               	jne	<addr>
               	cmpl	$0x66050866, <rip> # imm = 0x66050866
                                                # <addr>
               	setne	%al
               	movzbq	%al, %rax
               	popq	%r11
               	retq
