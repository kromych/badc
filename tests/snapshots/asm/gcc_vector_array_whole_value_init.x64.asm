
gcc_vector_array_whole_value_init.x64:	file format elf64-x86-64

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

<main>:
               	subq	$0x68, %rsp
               	vmovdqu	<rip>, %xmm2
               	vmovdqu	<rip>, %xmm1
               	vmovdqu	<rip>, %xmm0
               	movups	%xmm1, 0x10(%rsp)
               	movups	%xmm0, 0x20(%rsp)
               	cmpb	$0x38, 0x2f(%rsp)
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x68, %rsp
               	retq
               	movups	%xmm1, 0x10(%rsp)
               	movups	%xmm0, 0x20(%rsp)
               	cmpb	$0x38, 0x2f(%rsp)
               	je	<addr>
               	movl	$0x6, %eax
               	addq	$0x68, %rsp
               	retq
               	movups	%xmm1, 0x10(%rsp)
               	movups	%xmm0, 0x20(%rsp)
               	leaq	(%rsp), %rax
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rax)
               	movups	%xmm14, 0x10(%rax)
               	movups	%xmm14, 0x20(%rax)
               	movups	%xmm1, 0x10(%rsp)
               	movups	%xmm2, 0x10(%rsp)
               	leaq	(%rsp), %rax
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rax)
               	movups	%xmm14, 0x10(%rax)
               	movups	%xmm14, 0x20(%rax)
               	movups	%xmm2, 0x20(%rsp)
               	leaq	(%rsp), %rax
               	leaq	0x10(%rax), %rcx
               	movups	%xmm0, (%rcx)
               	addq	$0x20, %rax
               	movups	%xmm0, (%rax)
               	cmpb	$0x32, 0x19(%rsp)
               	jne	<addr>
               	cmpb	$0x38, 0x2f(%rsp)
               	je	<addr>
               	movl	$0xf, %eax
               	addq	$0x68, %rsp
               	retq
               	movups	%xmm1, 0x10(%rsp)
               	movups	%xmm0, 0x20(%rsp)
               	movups	%xmm1, 0x10(%rsp)
               	movups	%xmm0, 0x20(%rsp)
               	leaq	(%rsp), %rax
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rax)
               	movups	%xmm14, 0x10(%rax)
               	movups	%xmm14, 0x20(%rax)
               	movups	%xmm14, 0x30(%rax)
               	movups	%xmm1, 0x20(%rsp)
               	cmpb	$0x9, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x17, %eax
               	addq	$0x68, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x68, %rsp
               	retq
