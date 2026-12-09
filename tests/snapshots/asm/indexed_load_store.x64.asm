
indexed_load_store.x64:	file format elf64-x86-64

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
               	subq	$0x48, %rsp
               	movabsq	$0x200000001, %rax      # imm = 0x200000001
               	movabsq	$0x140000000a, %rcx     # imm = 0x140000000A
               	movq	%rax, (%rsp)
               	movq	%rcx, 0x20(%rsp)
               	movabsq	$0x400000003, %rax      # imm = 0x400000003
               	movabsq	$0x280000001e, %rcx     # imm = 0x280000001E
               	movq	%rax, 0x8(%rsp)
               	movq	%rcx, 0x28(%rsp)
               	movabsq	$0x600000005, %rax      # imm = 0x600000005
               	movabsq	$0x3c00000032, %rcx     # imm = 0x3C00000032
               	movq	%rax, 0x10(%rsp)
               	movq	%rcx, 0x30(%rsp)
               	movabsq	$0x800000007, %rax      # imm = 0x800000007
               	movabsq	$0x5000000046, %rcx     # imm = 0x5000000046
               	movq	%rax, 0x18(%rsp)
               	movq	%rcx, 0x38(%rsp)
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	movl	(%rsp,%rax,4), %edi
               	addl	$0x3, %edi
               	movl	0x20(%rsp,%rax,4), %r8d
               	subl	$0x3, %r8d
               	movl	%r8d, (%rsp,%rax,4)
               	movl	%edi, 0x20(%rsp,%rax,4)
               	movl	(%rsp,%rax,4), %r8d
               	imull	%edi, %r8d
               	addl	%r8d, %ecx
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movl	$0x1, %edx
               	cmpl	$0xb7c, %ecx            # imm = 0xB7C
               	cmovneq	%rdx, %rax
               	addq	$0x48, %rsp
               	retq
