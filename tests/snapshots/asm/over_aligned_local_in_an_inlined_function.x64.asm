
over_aligned_local_in_an_inlined_function.x64:	file format elf64-x86-64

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
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x40, %rsp
               	andq	$-0x40, %rsp
               	leaq	0x20(%rsp), %rdx
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rdx)
               	leaq	(%rsp), %rax
               	xorl	%ecx, %ecx
               	movabsq	$0x100000000, %rsi      # imm = 0x100000000
               	movq	%rsi, (%rsp)
               	movabsq	$0x300000002, %rsi      # imm = 0x300000002
               	movq	%rsi, 0x8(%rsp)
               	movabsq	$0x500000004, %rsi      # imm = 0x500000004
               	movq	%rsi, 0x10(%rsp)
               	movabsq	$0x700000006, %rsi      # imm = 0x700000006
               	movq	%rsi, 0x18(%rsp)
               	movl	$0x3e8, %esi            # imm = 0x3E8
               	testb	$0x1f, %al
               	cmovneq	%rsi, %rcx
               	movl	%ecx, %eax
               	addl	0x4(%rsp), %eax
               	addl	0x8(%rsp), %eax
               	addl	0xc(%rsp), %eax
               	addl	0x10(%rsp), %eax
               	addl	0x14(%rsp), %eax
               	addl	0x18(%rsp), %eax
               	movl	%eax, %esi
               	addl	0x1c(%rsp), %esi
               	leaq	(%rsp), %rcx
               	xorl	%eax, %eax
               	movw	$0x100, (%rsp)          # imm = 0x100
               	movb	$0x2, 0x2(%rsp)
               	movl	$0x3e8, %edi            # imm = 0x3E8
               	testb	$0x3f, %cl
               	cmoveq	%rax, %rdi
               	movsbq	0x1(%rsp), %rcx
               	addl	%edi, %ecx
               	movsbq	0x2(%rsp), %rdi
               	addl	%edi, %ecx
               	addl	%ecx, %esi
               	leaq	(%rsp), %rcx
               	movabsq	$0x200000001, %rdi      # imm = 0x200000001
               	movq	%rdi, (%rsp)
               	movabsq	$0x400000003, %rdi      # imm = 0x400000003
               	movq	%rdi, 0x8(%rsp)
               	movabsq	$0x600000005, %rdi      # imm = 0x600000005
               	movq	%rdi, 0x10(%rsp)
               	movabsq	$0x800000007, %rdi      # imm = 0x800000007
               	movq	%rdi, 0x18(%rsp)
               	movl	$0x3e8, %edi            # imm = 0x3E8
               	testb	$0x1f, %cl
               	cmoveq	%rax, %rdi
               	movl	%edi, %ecx
               	addl	(%rsp), %ecx
               	addl	0x4(%rsp), %ecx
               	addl	0x8(%rsp), %ecx
               	addl	0xc(%rsp), %ecx
               	addl	0x10(%rsp), %ecx
               	addl	0x14(%rsp), %ecx
               	addl	0x18(%rsp), %ecx
               	movl	%ecx, %edi
               	addl	0x1c(%rsp), %edi
               	leaq	(%rsp), %rcx
               	movw	$0x101, (%rsp)          # imm = 0x101
               	movb	$0x2, 0x2(%rsp)
               	movl	$0x3e8, %r8d            # imm = 0x3E8
               	xorl	%r9d, %r9d
               	testb	$0x3f, %cl
               	cmoveq	%r9, %r8
               	movsbq	(%rsp), %rcx
               	addl	%r8d, %ecx
               	movsbq	0x1(%rsp), %r8
               	addl	%r8d, %ecx
               	movsbq	0x2(%rsp), %r8
               	addl	%r8d, %ecx
               	addl	%edi, %ecx
               	addl	%ecx, %esi
               	leaq	(%rsp), %rcx
               	movabsq	$0x300000002, %rdi      # imm = 0x300000002
               	movq	%rdi, (%rsp)
               	movabsq	$0x500000004, %rdi      # imm = 0x500000004
               	movq	%rdi, 0x8(%rsp)
               	movabsq	$0x700000006, %rdi      # imm = 0x700000006
               	movq	%rdi, 0x10(%rsp)
               	movabsq	$0x900000008, %rdi      # imm = 0x900000008
               	movq	%rdi, 0x18(%rsp)
               	movl	$0x3e8, %edi            # imm = 0x3E8
               	testb	$0x1f, %cl
               	cmoveq	%rax, %rdi
               	movl	%edi, %ecx
               	addl	(%rsp), %ecx
               	addl	0x4(%rsp), %ecx
               	addl	0x8(%rsp), %ecx
               	addl	0xc(%rsp), %ecx
               	addl	0x10(%rsp), %ecx
               	addl	0x14(%rsp), %ecx
               	addl	0x18(%rsp), %ecx
               	movl	%ecx, %edi
               	addl	0x1c(%rsp), %edi
               	leaq	(%rsp), %rcx
               	movw	$0x102, (%rsp)          # imm = 0x102
               	movb	$0x2, 0x2(%rsp)
               	movl	$0x3e8, %r8d            # imm = 0x3E8
               	testb	$0x3f, %cl
               	cmovneq	%r8, %rax
               	movsbq	(%rsp), %rcx
               	addl	%ecx, %eax
               	movsbq	0x1(%rsp), %rcx
               	addl	%ecx, %eax
               	movsbq	0x2(%rsp), %rcx
               	addl	%ecx, %eax
               	addl	%edi, %eax
               	addl	%esi, %eax
               	cmpl	$0x78, %eax
               	jne	<addr>
               	testb	$0xf, %dl
               	jne	<addr>
               	xorl	%eax, %eax
               	leave
               	retq
               	movl	$0x1, %eax
               	jmp	<addr>
