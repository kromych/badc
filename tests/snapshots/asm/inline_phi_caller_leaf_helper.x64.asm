
inline_phi_caller_leaf_helper.x64:	file format elf64-x86-64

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
               	subq	$0x28, %rsp
               	leaq	(%rsp), %r9
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%r9)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%r9)
               	movl	$0x6a09e667, %ecx       # imm = 0x6A09E667
               	movl	$0xbb67ae85, %edx       # imm = 0xBB67AE85
               	movl	$0x3c6ef372, %esi       # imm = 0x3C6EF372
               	xorl	%eax, %eax
               	movl	%ecx, %r8d
               	andl	%edx, %r8d
               	movl	%ecx, %edi
               	notl	%edi
               	andl	%esi, %edi
               	xorl	%edi, %r8d
               	movl	%r8d, %esi
               	addl	(%rsp,%rax,4), %esi
               	incq	%rax
               	xchgq	%rdx, %rsi
               	xchgq	%rcx, %rdx
               	cmpl	$0x8, %eax
               	jl	<addr>
               	xorl	%edx, %ecx
               	xorl	%esi, %ecx
               	xorl	%eax, %eax
               	movl	$0x1, %edx
               	cmpl	$0xff6fffef, %ecx       # imm = 0xFF6FFFEF
               	cmovneq	%rdx, %rax
               	addq	$0x28, %rsp
               	retq
