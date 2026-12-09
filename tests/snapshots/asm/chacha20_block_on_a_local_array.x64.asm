
chacha20_block_on_a_local_array.x64:	file format elf64-x86-64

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

<chacha_block>:
               	subq	$0x78, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	movq	%rdi, 0x38(%rsp)
               	leaq	0x60(%rsp), %rax
               	movups	(%rsi), %xmm14
               	movups	%xmm14, (%rax)
               	movups	0x10(%rsi), %xmm14
               	movups	%xmm14, 0x10(%rax)
               	movups	0x20(%rsi), %xmm14
               	movups	%xmm14, 0x20(%rax)
               	movups	0x30(%rsi), %xmm14
               	movups	%xmm14, 0x30(%rax)
               	xorl	%ecx, %ecx
               	movl	0x60(%rsp), %edx
               	movl	0x70(%rsp), %eax
               	leal	(%rdx,%rax), %esi
               	movl	0x90(%rsp), %edx
               	movl	%esi, %r8d
               	xorq	%r8, %rdx
               	rorl	$0x10, %edx
               	movl	0x80(%rsp), %r8d
               	addl	%edx, %r8d
               	movl	%r8d, %r9d
               	xorq	%r9, %rax
               	rorl	$0x14, %eax
               	leal	(%rsi,%rax), %r13d
               	movl	%edx, %edx
               	movl	%r13d, %esi
               	xorq	%rsi, %rdx
               	rorl	$0x18, %edx
               	leal	(%r8,%rdx), %r14d
               	movl	%eax, %eax
               	movl	%r14d, %esi
               	xorq	%rsi, %rax
               	rorl	$0x19, %eax
               	movl	0x64(%rsp), %esi
               	movl	0x74(%rsp), %r8d
               	leal	(%rsi,%r8), %r9d
               	movl	0x94(%rsp), %esi
               	movl	%r9d, %r8d
               	xorq	%r8, %rsi
               	rorl	$0x10, %esi
               	movl	0x84(%rsp), %r8d
               	leal	(%r8,%rsi), %r10d
               	movl	0x74(%rsp), %r8d
               	movl	%r10d, %r11d
               	xorq	%r11, %r8
               	rorl	$0x14, %r8d
               	leal	(%r9,%r8), %r15d
               	movl	%esi, %esi
               	movl	%r15d, %r9d
               	xorq	%r9, %rsi
               	rorl	$0x18, %esi
               	leal	(%r10,%rsi), %ebp
               	movl	%r8d, %r8d
               	movl	%ebp, %r9d
               	xorq	%r9, %r8
               	rorl	$0x19, %r8d
               	movl	0x68(%rsp), %r9d
               	movl	0x78(%rsp), %r10d
               	addq	%r9, %r10
               	movl	0x98(%rsp), %r9d
               	movl	%r10d, %r11d
               	xorq	%r11, %r9
               	rorl	$0x10, %r9d
               	movl	0x88(%rsp), %r11d
               	leaq	(%r11,%r9), %rbx
               	movl	0x78(%rsp), %edi
               	movl	%ebx, %r11d
               	xorq	%r11, %rdi
               	rorl	$0x14, %edi
               	addq	%rdi, %r10
               	movl	%r9d, %r9d
               	movq	%r10, 0x58(%rsp)
               	movl	%r10d, %r10d
               	xorq	%r10, %r9
               	rorl	$0x18, %r9d
               	leaq	(%rbx,%r9), %r10
               	movl	%edi, %edi
               	movq	%r10, 0x50(%rsp)
               	movl	%r10d, %r10d
               	xorq	%r10, %rdi
               	rorl	$0x19, %edi
               	movl	0x6c(%rsp), %r10d
               	movl	0x7c(%rsp), %r11d
               	addq	%r11, %r10
               	movl	0x9c(%rsp), %ebx
               	movq	%r10, 0x48(%rsp)
               	movl	%r10d, %r10d
               	xorq	%r10, %rbx
               	rorl	$0x10, %ebx
               	movl	0x8c(%rsp), %r10d
               	addq	%rbx, %r10
               	movl	0x7c(%rsp), %r12d
               	movq	%r10, 0x40(%rsp)
               	movl	%r10d, %r10d
               	xorq	%r10, %r12
               	rorl	$0x14, %r12d
               	movq	0x48(%rsp), %r10
               	addq	%r12, %r10
               	movl	%ebx, %ebx
               	movq	%r10, 0x48(%rsp)
               	movl	%r10d, %r10d
               	xorq	%r10, %rbx
               	rorl	$0x18, %ebx
               	movq	0x40(%rsp), %r10
               	addq	%rbx, %r10
               	movl	%r12d, %r12d
               	movq	%r10, 0x40(%rsp)
               	movl	%r10d, %r10d
               	xorq	%r10, %r12
               	rorl	$0x19, %r12d
               	addl	%r8d, %r13d
               	movl	%ebx, %ebx
               	movl	%r13d, %r10d
               	xorq	%r10, %rbx
               	rorl	$0x10, %ebx
               	movq	0x50(%rsp), %r10
               	addq	%rbx, %r10
               	movl	%r8d, %r8d
               	movq	%r10, 0x50(%rsp)
               	movl	%r10d, %r10d
               	xorq	%r10, %r8
               	rorl	$0x14, %r8d
               	leal	(%r13,%r8), %r10d
               	movl	%r10d, 0x60(%rsp)
               	movl	%ebx, %ebx
               	movl	%r10d, %r10d
               	xorq	%r10, %rbx
               	rorl	$0x18, %ebx
               	movl	%ebx, 0x9c(%rsp)
               	movq	0x50(%rsp), %r10
               	addl	%ebx, %r10d
               	movl	%r10d, 0x88(%rsp)
               	movl	%r8d, %r8d
               	movl	%r10d, %r10d
               	xorq	%r10, %r8
               	rorl	$0x19, %r8d
               	movl	%r8d, 0x74(%rsp)
               	leal	(%r15,%rdi), %ebx
               	movl	%edx, %edx
               	movl	%ebx, %r8d
               	xorq	%r8, %rdx
               	rorl	$0x10, %edx
               	movq	0x40(%rsp), %r10
               	addl	%edx, %r10d
               	movl	%edi, %r8d
               	movl	%r10d, %r11d
               	xorq	%r11, %r8
               	rorl	$0x14, %r8d
               	leal	(%rbx,%r8), %r11d
               	movl	%r11d, 0x64(%rsp)
               	movl	%edx, %edx
               	movl	%r11d, %r11d
               	xorq	%r11, %rdx
               	rorl	$0x18, %edx
               	movl	%edx, 0x90(%rsp)
               	addl	%edx, %r10d
               	movl	%r10d, 0x8c(%rsp)
               	movl	%r8d, %edx
               	movl	%r10d, %r8d
               	xorq	%r8, %rdx
               	rorl	$0x19, %edx
               	movl	%edx, 0x78(%rsp)
               	movq	0x58(%rsp), %r8
               	addl	%r12d, %r8d
               	movl	%esi, %edx
               	movl	%r8d, %esi
               	xorq	%rsi, %rdx
               	rorl	$0x10, %edx
               	leal	(%r14,%rdx), %r10d
               	movl	%r12d, %esi
               	movl	%r10d, %r11d
               	xorq	%r11, %rsi
               	rorl	$0x14, %esi
               	addl	%esi, %r8d
               	movl	%r8d, 0x68(%rsp)
               	movl	%edx, %edx
               	movl	%r8d, %r8d
               	xorq	%r8, %rdx
               	rorl	$0x18, %edx
               	movl	%edx, 0x94(%rsp)
               	leal	(%r10,%rdx), %r8d
               	movl	%r8d, 0x80(%rsp)
               	movl	%esi, %edx
               	movl	%r8d, %esi
               	xorq	%rsi, %rdx
               	rorl	$0x19, %edx
               	movl	%edx, 0x7c(%rsp)
               	movq	0x48(%rsp), %rsi
               	addl	%eax, %esi
               	movl	%r9d, %edx
               	movl	%esi, %r8d
               	xorq	%r8, %rdx
               	rorl	$0x10, %edx
               	leal	(%rbp,%rdx), %r8d
               	movl	%eax, %eax
               	movl	%r8d, %r9d
               	xorq	%r9, %rax
               	rorl	$0x14, %eax
               	addl	%eax, %esi
               	movl	%esi, 0x6c(%rsp)
               	movl	%edx, %edx
               	movl	%esi, %esi
               	xorq	%rsi, %rdx
               	rorl	$0x18, %edx
               	movl	%edx, 0x98(%rsp)
               	addl	%r8d, %edx
               	movl	%edx, 0x84(%rsp)
               	movl	%eax, %eax
               	movl	%edx, %edx
               	xorq	%rdx, %rax
               	rorl	$0x19, %eax
               	movl	%eax, 0x70(%rsp)
               	incl	%ecx
               	cmpl	$0xa, %ecx
               	jl	<addr>
               	movl	0x60(%rsp), %eax
               	leal	0x61707865(%rax), %ecx
               	movq	0x38(%rsp), %rax
               	movl	%ecx, (%rax)
               	movl	0x64(%rsp), %ecx
               	addl	$0x3320646e, %ecx       # imm = 0x3320646E
               	movl	%ecx, 0x4(%rax)
               	movl	0x68(%rsp), %ecx
               	addl	$0x79622d32, %ecx       # imm = 0x79622D32
               	movl	%ecx, 0x8(%rax)
               	movl	0x6c(%rsp), %ecx
               	addl	$0x6b206574, %ecx       # imm = 0x6B206574
               	movl	%ecx, 0xc(%rax)
               	movl	0x70(%rsp), %ecx
               	addl	$0x3020100, %ecx        # imm = 0x3020100
               	movl	%ecx, 0x10(%rax)
               	movl	0x74(%rsp), %ecx
               	addl	$0x7060504, %ecx        # imm = 0x7060504
               	movl	%ecx, 0x14(%rax)
               	movl	0x78(%rsp), %ecx
               	addl	$0xb0a0908, %ecx        # imm = 0xB0A0908
               	movl	%ecx, 0x18(%rax)
               	movl	0x7c(%rsp), %ecx
               	addl	$0xf0e0d0c, %ecx        # imm = 0xF0E0D0C
               	movl	%ecx, 0x1c(%rax)
               	movl	0x80(%rsp), %ecx
               	addl	$0x13121110, %ecx       # imm = 0x13121110
               	movl	%ecx, 0x20(%rax)
               	movl	0x84(%rsp), %ecx
               	addl	$0x17161514, %ecx       # imm = 0x17161514
               	movl	%ecx, 0x24(%rax)
               	movl	0x88(%rsp), %ecx
               	addl	$0x1b1a1918, %ecx       # imm = 0x1B1A1918
               	movl	%ecx, 0x28(%rax)
               	movl	0x8c(%rsp), %ecx
               	addl	$0x1f1e1d1c, %ecx       # imm = 0x1F1E1D1C
               	movl	%ecx, 0x2c(%rax)
               	movl	0x90(%rsp), %ecx
               	incl	%ecx
               	movl	%ecx, 0x30(%rax)
               	movl	0x94(%rsp), %ecx
               	addl	$0x9000000, %ecx        # imm = 0x9000000
               	movl	%ecx, 0x34(%rax)
               	movl	0x98(%rsp), %ecx
               	addl	$0x4a000000, %ecx       # imm = 0x4A000000
               	movl	%ecx, 0x38(%rax)
               	movl	0x9c(%rsp), %ecx
               	movl	%ecx, 0x3c(%rax)
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x78, %rsp
               	retq

<main>:
               	subq	$0x48, %rsp
               	leaq	(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	xorl	%eax, %eax
               	movl	(%rsp), %ecx
               	cmpl	$0xe4e7f110, %ecx       # imm = 0xE4E7F110
               	je	<addr>
               	incl	%eax
               	addq	$0x48, %rsp
               	retq
               	movl	$0x1, %eax
               	movl	0x4(%rsp), %ecx
               	cmpl	$0x15593bd1, %ecx       # imm = 0x15593BD1
               	jne	<addr>
               	movl	$0x2, %eax
               	movl	0x8(%rsp), %ecx
               	cmpl	$0x1fdd0f50, %ecx       # imm = 0x1FDD0F50
               	jne	<addr>
               	movl	$0x3, %eax
               	movl	0xc(%rsp), %ecx
               	cmpl	$0xc47120a3, %ecx       # imm = 0xC47120A3
               	jne	<addr>
               	movl	$0x4, %eax
               	movl	0x10(%rsp), %ecx
               	cmpl	$0xc7f4d1c7, %ecx       # imm = 0xC7F4D1C7
               	jne	<addr>
               	movl	$0x5, %eax
               	movl	0x14(%rsp), %ecx
               	cmpl	$0x368c033, %ecx        # imm = 0x368C033
               	jne	<addr>
               	movl	$0x6, %eax
               	movl	0x18(%rsp), %ecx
               	cmpl	$0x9aaa2204, %ecx       # imm = 0x9AAA2204
               	jne	<addr>
               	movl	$0x7, %eax
               	movl	0x1c(%rsp), %ecx
               	cmpl	$0x4e6cd4c3, %ecx       # imm = 0x4E6CD4C3
               	jne	<addr>
               	movl	$0x8, %eax
               	movl	0x20(%rsp), %ecx
               	cmpl	$0x466482d2, %ecx       # imm = 0x466482D2
               	jne	<addr>
               	movl	$0x9, %eax
               	movl	0x24(%rsp), %ecx
               	cmpl	$0x9aa9f07, %ecx        # imm = 0x9AA9F07
               	jne	<addr>
               	movl	$0xa, %eax
               	movl	0x28(%rsp), %ecx
               	cmpl	$0x5d7c214, %ecx        # imm = 0x5D7C214
               	jne	<addr>
               	movl	$0xb, %eax
               	movl	0x2c(%rsp), %ecx
               	cmpl	$0xa2028bd9, %ecx       # imm = 0xA2028BD9
               	jne	<addr>
               	movl	$0xc, %eax
               	movl	0x30(%rsp), %ecx
               	cmpl	$0xd19c12b5, %ecx       # imm = 0xD19C12B5
               	jne	<addr>
               	movl	$0xd, %eax
               	movl	0x34(%rsp), %ecx
               	cmpl	$0xb94e16de, %ecx       # imm = 0xB94E16DE
               	jne	<addr>
               	movl	$0xe, %eax
               	movl	0x38(%rsp), %ecx
               	cmpl	$0xe883d0cb, %ecx       # imm = 0xE883D0CB
               	jne	<addr>
               	movl	$0xf, %eax
               	movl	0x3c(%rsp), %ecx
               	cmpl	$0x4e3c50a2, %ecx       # imm = 0x4E3C50A2
               	jne	<addr>
               	xorl	%eax, %eax
               	addq	$0x48, %rsp
               	retq
