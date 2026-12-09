
inline_local_array_callee.x64:	file format elf64-x86-64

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

<f1>:
               	movl	%edi, %eax
               	shll	%eax
               	movl	%edi, %ecx
               	subl	%eax, %ecx
               	imull	$0x64, %ecx, %eax
               	addl	%edi, %eax
               	retq

<f2>:
               	leal	0x1(%rdi), %eax
               	shll	%edi
               	leal	(%rax,%rdi), %ecx
               	imull	$0x64, %ecx, %ecx
               	addl	%ecx, %eax
               	retq

<f3>:
               	leal	0x1(%rdi), %eax
               	movl	%eax, %ecx
               	shll	%ecx
               	imull	$0x64, %ecx, %ecx
               	addl	%ecx, %eax
               	retq

<main>:
               	xorl	%ecx, %ecx
               	movq	$-0x4, %rax
               	movl	%eax, %edx
               	shll	%edx
               	movl	%eax, %esi
               	subl	%edx, %esi
               	imull	$0xf4243, %ecx, %ecx    # imm = 0xF4243
               	imull	$0x7, %esi, %esi
               	addl	%eax, %esi
               	leal	(%rcx,%rsi), %edi
               	leal	0x1(%rax), %ecx
               	leal	-0x1(%rax), %esi
               	movl	%ecx, %r8d
               	subl	%esi, %r8d
               	imull	$0xf4243, %edi, %edi    # imm = 0xF4243
               	imull	$0x7, %r8d, %r8d
               	addl	%ecx, %r8d
               	addl	%r8d, %edi
               	movl	%edx, %r8d
               	subl	%eax, %r8d
               	imull	$0xf4243, %edi, %edi    # imm = 0xF4243
               	imull	$0x7, %r8d, %r8d
               	addl	%r8d, %edx
               	addl	%edi, %edx
               	movl	%esi, %edi
               	subl	%ecx, %edi
               	imull	$0xf4243, %edx, %edx    # imm = 0xF4243
               	imull	$0x7, %edi, %edi
               	addl	%edi, %esi
               	addl	%esi, %edx
               	addl	%eax, %ecx
               	imull	$0xf4243, %edx, %edx    # imm = 0xF4243
               	imull	$0x7, %ecx, %ecx
               	addl	%eax, %ecx
               	leal	(%rdx,%rcx), %esi
               	leal	0x1(%rax), %edx
               	movl	%eax, %ecx
               	shll	%ecx
               	leal	(%rdx,%rcx), %edi
               	imull	$0xf4243, %esi, %esi    # imm = 0xF4243
               	imull	$0x7, %edi, %edi
               	addl	%edi, %edx
               	addl	%edx, %esi
               	leal	-0x1(%rax), %edx
               	leal	(%rcx,%rdx), %edi
               	imull	$0xf4243, %esi, %esi    # imm = 0xF4243
               	imull	$0x7, %edi, %edi
               	addl	%ecx, %edi
               	addl	%edi, %esi
               	leal	(%rdx,%rax), %edi
               	imull	$0xf4243, %esi, %esi    # imm = 0xF4243
               	imull	$0x7, %edi, %edi
               	addl	%edi, %edx
               	addl	%esi, %edx
               	imull	$0xf4243, %edx, %edx    # imm = 0xF4243
               	imull	$0x7, %ecx, %ecx
               	addl	%eax, %ecx
               	addl	%edx, %ecx
               	leal	0x1(%rax), %edx
               	movl	%edx, %esi
               	shll	%esi
               	imull	$0xf4243, %ecx, %ecx    # imm = 0xF4243
               	imull	$0x7, %esi, %esi
               	addl	%edx, %esi
               	addl	%ecx, %esi
               	movl	%eax, %ecx
               	shll	%ecx
               	movl	%ecx, %edi
               	shll	%edi
               	imull	$0xf4243, %esi, %esi    # imm = 0xF4243
               	imull	$0x7, %edi, %edi
               	addl	%edi, %ecx
               	addl	%esi, %ecx
               	decl	%eax
               	movl	%eax, %esi
               	shll	%esi
               	imull	$0xf4243, %ecx, %ecx    # imm = 0xF4243
               	imull	$0x7, %esi, %esi
               	addl	%esi, %eax
               	addl	%eax, %ecx
               	movq	%rdx, %rax
               	nopw	(%rax,%rax)
               	cmpl	$0x4, %eax
               	jle	<addr>
               	cmpl	$0x33f7f8d8, %ecx       # imm = 0x33F7F8D8
               	je	<addr>
               	movl	$0x6, %eax
               	retq
               	xorl	%eax, %eax
               	retq
