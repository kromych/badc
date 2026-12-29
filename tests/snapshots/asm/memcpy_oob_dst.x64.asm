
memcpy_oob_dst.x64:	file format elf64-x86-64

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
               	subq	$0x78, %rsp
               	leaq	0x8(%rsp), %rax
               	leaq	(%rsp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movups	0x20(%rax), %xmm14
               	movups	%xmm14, 0x20(%rcx)
               	movups	0x30(%rax), %xmm14
               	movups	%xmm14, 0x30(%rcx)
               	movups	0x40(%rax), %xmm14
               	movups	%xmm14, 0x40(%rcx)
               	movups	0x50(%rax), %xmm14
               	movups	%xmm14, 0x50(%rcx)
               	movl	0x60(%rax), %r10d
               	movl	%r10d, 0x60(%rcx)
               	xorl	%eax, %eax
               	addq	$0x78, %rsp
               	retq
