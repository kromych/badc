
pointer_to_array_cast.x64:	file format elf64-x86-64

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
               	subq	$0x38, %rsp
               	leaq	(%rsp), %rcx
               	xorl	%eax, %eax
               	vmovdqu	<rip>, %xmm0
               	vpmullw	<rip>, %xmm0, %xmm1
               	leaq	(%rcx,%rax), %rdx
               	movups	%xmm1, (%rdx)
               	vpaddw	<rip>, %xmm0, %xmm0
               	addq	$0x10, %rax
               	cmpq	$0x30, %rax
               	jne	<addr>
               	leaq	(%rsp), %rax
               	leaq	0x10(%rax), %rcx
               	subq	%rax, %rcx
               	cmpq	$0x10, %rcx
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0x38, %rsp
               	retq
               	cmpw	$0x1e, 0x14(%rsp)
               	je	<addr>
               	movl	$0x6, %eax
               	addq	$0x38, %rsp
               	retq
               	cmpw	$0x12, 0xc(%rsp)
               	je	<addr>
               	movl	$0x9, %eax
               	addq	$0x38, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x38, %rsp
               	retq
